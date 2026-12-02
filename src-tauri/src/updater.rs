//! Self-update from this repo's GitHub releases (Windows).
//! Reference module for desktop apps, Tauri apps and CLIs built by the /projet chain
//! (taken from PokAgent's src/updater.rs, made generic).
//! Copy to src/updater.rs (Tauri: src-tauri/src/updater.rs), set REPO, keep the tests.
//! If the latest release has a higher version: download <APP>.exe, check it against
//! <APP>.exe.sha256 from the same release, swap the running exe, then the caller restarts.
//! HTTP via WinHTTP, hashing via BCrypt: no extra crate besides `windows` and `serde_json`.
//! Written for windows 0.62 (`cargo fmt` + `clippy -D warnings` clean); on older windows crates
//! (where WinHttpConnect takes a u16 port) write `INTERNET_DEFAULT_HTTPS_PORT as u16`.
//!
//! Cargo.toml:
//!   serde_json = "1"
//!   [dependencies.windows] features = ["Win32_Foundation", "Win32_Networking_WinHttp", "Win32_Security", "Win32_Security_Cryptography"]
//!
//! Scheduling (desktop / Tauri): background thread, first check 60 s after launch, then every 6 h,
//! skipped if the user disabled auto-update in the config; on Outcome::Installed -> restart
//! (spawn current_exe with the same args, then exit). Call cleanup() at startup.
//! CLI: `<app> update` runs check_and_install(true); plus at most one silent check per 24 h
//! (timestamp file in data_dir()) that only prints "new version vX.Y.Z available, run `<app> update`".

//! Deckette: on macOS/Linux there is no in-place install, only `latest_newer()` (via the system
//! `curl`), which the app turns into a "new version" notice with a link to the release.

use serde_json::Value;
#[cfg(windows)]
use std::path::PathBuf;
#[cfg(windows)]
use windows::Win32::Networking::WinHttp::*;
#[cfg(windows)]
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
#[cfg(windows)]
use windows::core::{PCWSTR, w};

pub const REPO: &str = "williamloree/deckette";
#[cfg_attr(not(windows), allow(dead_code))]
pub const APP: &str = env!("CARGO_PKG_NAME");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Minisign (ed25519) public key of the release signing key, id C475B374EBA8CC62.
/// The private key lives outside the repo; see docs/signature.md.
pub const PUBLIC_KEY: &str = "RWRizKjrdLN1xJ+r4S2DbCrWDMN+QqHKpsRaT/phA13Zmr2CUmgVGtDM";

/// Checks a minisign signature (deckette.exe.minisig) of `data` against `public_key`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn verify(data: &[u8], signature: &str, public_key: &str) -> Result<(), String> {
    let pk = minisign_verify::PublicKey::from_base64(public_key)
        .map_err(|e| format!("public key: {e}"))?;
    let sig = minisign_verify::Signature::decode(signature)
        .map_err(|e| format!("invalid signature file: {e}"))?;
    pk.verify(data, &sig, false)
        .map_err(|e| format!("signature rejected ({e}): update refused"))
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[cfg(windows)]
struct Handle(*mut core::ffi::c_void);
#[cfg(windows)]
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
const MAX_EXE: usize = 50 << 20;
const MAX_TEXT: usize = 64 << 10;

/// HTTPS GET of at most `max` bytes; redirects (release asset downloads) are followed.
#[cfg(windows)]
fn get(url: &str, max: usize) -> Result<Vec<u8>, String> {
    let rest = url.strip_prefix("https://").ok_or("not an HTTPS url")?;
    let (host, path) = match rest.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (rest, "/".to_string()),
    };
    let (whost, wpath) = (wide(host), wide(&path));
    let agent = wide(&format!("{APP}-updater"));
    unsafe {
        let s = Handle(WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if s.0.is_null() {
            return Err("WinHttpOpen".into());
        }
        let c = Handle(WinHttpConnect(
            s.0,
            PCWSTR(whost.as_ptr()),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if c.0.is_null() {
            return Err("connect failed".into());
        }
        let r = Handle(WinHttpOpenRequest(
            c.0,
            w!("GET"),
            PCWSTR(wpath.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if r.0.is_null() {
            return Err("request failed".into());
        }
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(|e| e.to_string())?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|e| e.to_string())?;
        let mut code: u32 = 0;
        let mut len = 4u32;
        WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut code as *mut u32 as *mut _),
            &mut len,
            std::ptr::null_mut(),
        )
        .map_err(|e| e.to_string())?;
        if code != 200 {
            return Err(format!("HTTP {code}"));
        }
        let mut out = Vec::new();
        loop {
            let mut avail = 0u32;
            WinHttpQueryDataAvailable(r.0, &mut avail).map_err(|e| e.to_string())?;
            if avail == 0 {
                break;
            }
            let start = out.len();
            if start + avail as usize > max {
                return Err(format!("response larger than {max} bytes"));
            }
            out.resize(start + avail as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(r.0, out[start..].as_mut_ptr() as *mut _, avail, &mut read)
                .map_err(|e| e.to_string())?;
            out.truncate(start + read as usize);
        }
        Ok(out)
    }
}

#[cfg(windows)]
fn sha256_hex(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    unsafe {
        let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out);
    }
    out.iter().map(|b| format!("{b:02x}")).collect()
}

fn parse_ver(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

pub fn newer(remote: &str, local: &str) -> bool {
    parse_ver(remote) > parse_ver(local)
}

#[cfg(windows)]
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(APP)
}

#[cfg(windows)]
/// Last version already tried: avoids a loop if a release is mis-versioned.
fn tried_file() -> PathBuf {
    data_dir().join("update_tried.txt")
}

#[cfg(windows)]
pub enum Outcome {
    UpToDate,
    Installed(String),
}

#[cfg(windows)]
/// Looks for a newer release and installs it in place of the running exe. Caller restarts.
pub fn check_and_install(manual: bool) -> Result<Outcome, String> {
    let body = get(
        &format!("https://api.github.com/repos/{REPO}/releases/latest"),
        MAX_TEXT,
    )?;
    let rel: Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    let tag = rel
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or("release without tag")?
        .to_string();
    if !newer(&tag, VERSION) {
        return Ok(Outcome::UpToDate);
    }
    if !manual && std::fs::read_to_string(tried_file()).ok().as_deref() == Some(tag.as_str()) {
        return Ok(Outcome::UpToDate);
    }
    let asset = |name: &str| -> Option<String> {
        rel.get("assets")?
            .as_array()?
            .iter()
            .find(|a| a.get("name").and_then(Value::as_str) == Some(name))?
            .get("browser_download_url")?
            .as_str()
            .map(str::to_string)
    };
    let exe_name = format!("{APP}.exe");
    let exe_url = asset(&exe_name).ok_or(format!("{exe_name} missing from release"))?;
    let sha_url = asset(&format!("{exe_name}.sha256"))
        .ok_or(format!("{exe_name}.sha256 missing from release"))?;
    let expected: String = String::from_utf8_lossy(&get(&sha_url, MAX_TEXT)?)
        .chars()
        .take(64)
        .collect::<String>()
        .to_lowercase();
    let sig_url = asset(&format!("{exe_name}.minisig")).ok_or(format!(
        "{exe_name}.minisig missing from release: update refused"
    ))?;
    let sig = String::from_utf8_lossy(&get(&sig_url, MAX_TEXT)?).into_owned();
    let exe = get(&exe_url, MAX_EXE)?;
    if sha256_hex(&exe) != expected {
        return Err("SHA-256 mismatch: download rejected".into());
    }
    // The SHA-256 only guards against corruption; the signature proves the exe is ours.
    verify(&exe, &sig, PUBLIC_KEY)?;
    let cur = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = cur.with_extension("exe.new");
    let old = cur.with_extension("exe.old");
    std::fs::write(&new, &exe).map_err(|e| format!("write failed: {e}"))?;
    let _ = std::fs::remove_file(&old);
    // Windows allows renaming a running executable.
    std::fs::rename(&cur, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&new, &cur) {
        let _ = std::fs::rename(&old, &cur);
        return Err(e.to_string());
    }
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(tried_file(), &tag);
    Ok(Outcome::Installed(tag))
}

#[cfg(windows)]
/// Removes the previous exe left by the last update. Call at startup.
pub fn cleanup() {
    if let Ok(cur) = std::env::current_exe() {
        let _ = std::fs::remove_file(cur.with_extension("exe.old"));
        let _ = std::fs::remove_file(cur.with_extension("exe.new"));
    }
}

pub fn release_url() -> String {
    format!("https://github.com/{REPO}/releases/latest")
}

/// macOS/Linux: the latest release tag if it is newer than this build.
#[cfg(not(windows))]
pub fn latest_newer() -> Result<Option<String>, String> {
    let out = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "15",
            "--proto",
            "=https",
            "--max-filesize",
        ])
        .arg(MAX_TEXT.to_string())
        .args(["-H", "User-Agent: deckette-updater"])
        .arg(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .output()
        .map_err(|e| format!("curl : {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    tag_if_newer(&out.stdout)
}

#[cfg_attr(windows, allow(dead_code))]
fn tag_if_newer(body: &[u8]) -> Result<Option<String>, String> {
    let rel: Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let tag = rel
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or("release without tag")?;
    Ok(newer(tag, VERSION).then(|| tag.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(newer("v0.2.0", "0.1.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(newer("v0.10.0", "0.9.0"));
        assert!(!newer("v0.1.0", "0.1.0"));
        assert!(!newer("v0.0.9", "0.1.0"));
        assert_eq!(
            tag_if_newer(br#"{"tag_name":"v99.0.0"}"#)
                .unwrap()
                .as_deref(),
            Some("v99.0.0")
        );
        assert_eq!(tag_if_newer(br#"{"tag_name":"v0.0.1"}"#).unwrap(), None);
        assert!(tag_if_newer(b"{}").is_err());
    }
    fn keypair() -> (String, minisign::SecretKey) {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        (kp.pk.to_base64(), kp.sk)
    }

    fn sign(sk: &minisign::SecretKey, data: &[u8]) -> String {
        minisign::sign(None, sk, std::io::Cursor::new(data), None, None)
            .unwrap()
            .into_string()
    }

    #[test]
    fn signatures() {
        let exe = b"MZ fake deckette.exe".to_vec();
        let (pk, sk) = keypair();
        let sig = sign(&sk, &exe);
        assert!(verify(&exe, &sig, &pk).is_ok());
        // One byte changed.
        let mut bad = exe.clone();
        bad[3] ^= 1;
        assert!(verify(&bad, &sig, &pk).is_err());
        // Signed by another key.
        let (_, other) = keypair();
        assert!(verify(&exe, &sign(&other, &exe), &pk).is_err());
        // Missing or garbage signature.
        assert!(verify(&exe, "", &pk).is_err());
        // The embedded key is a valid minisign key and refuses a foreign signature.
        assert!(verify(&exe, &sig, PUBLIC_KEY).is_err());
        assert!(minisign_verify::PublicKey::from_base64(PUBLIC_KEY).is_ok());
    }

    #[test]
    #[cfg(windows)]
    fn sha() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    /// Checks a real release file against the embedded key:
    /// DECKETTE_EXE=deckette.exe cargo test signed_file -- --ignored  (reads deckette.exe.minisig)
    #[test]
    #[ignore]
    fn signed_file() {
        let exe = std::env::var("DECKETTE_EXE").unwrap();
        let data = std::fs::read(&exe).unwrap();
        let sig = std::fs::read_to_string(format!("{exe}.minisig")).unwrap();
        verify(&data, &sig, PUBLIC_KEY).unwrap();
    }

    /// Network: cargo test http -- --ignored
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn http() {
        let body = get(&format!("https://api.github.com/repos/{REPO}"), MAX_TEXT).unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["full_name"], REPO);
    }
}
