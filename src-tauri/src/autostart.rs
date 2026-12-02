//! Start with the system, written by hand so the exe path is always quoted and escaped
//! (Windows Run value, Linux autostart .desktop, macOS LaunchAgent plist).

pub const ARG: &str = "--minimized";

fn check(exe: &str) -> Result<(), String> {
    if exe.is_empty() || exe.chars().any(char::is_control) {
        return Err("chemin de l'exécutable invalide".into());
    }
    Ok(())
}

/// Windows Run value: `"C:\dossier avec espaces\deckette.exe" --minimized`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn run_value(exe: &str) -> Result<String, String> {
    check(exe)?;
    if exe.contains('"') {
        return Err("chemin de l'exécutable invalide".into());
    }
    Ok(format!("\"{exe}\" {ARG}"))
}

/// Linux autostart entry. Desktop Entry spec: the argument is quoted with `" ` $ \` escaped,
/// `%` doubled, then backslashes escaped once more as a string value.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn desktop_file(exe: &str) -> Result<String, String> {
    check(exe)?;
    let mut q = String::new();
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                q.push('\\');
                q.push(c);
            }
            '%' => q.push_str("%%"),
            _ => q.push(c),
        }
    }
    let q = q.replace('\\', "\\\\");
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Deckette\nExec=\"{q}\" {ARG}\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"
    ))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// macOS LaunchAgent.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn plist(exe: &str) -> Result<String, String> {
    check(exe)?;
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>fr.williamloree.deckette</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>{ARG}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#,
        xml(exe)
    ))
}

fn exe_path() -> Result<String, String> {
    // An AppImage runs from a temporary mount: register the AppImage file itself.
    if let Some(p) = std::env::var_os("APPIMAGE").filter(|_| cfg!(target_os = "linux")) {
        return Ok(p.to_string_lossy().into_owned());
    }
    let p = std::env::current_exe().map_err(|e| e.to_string())?;
    p.to_str()
        .map(str::to_string)
        .ok_or_else(|| "chemin de l'exécutable non UTF-8".into())
}

#[cfg(windows)]
pub fn set(on: bool) -> Result<(), String> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW,
    };
    use windows::core::w;
    const KEY: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    unsafe {
        if !on {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, w!("Deckette"));
            // Already absent is fine.
            return if r.is_ok() || r.0 == 2 {
                Ok(())
            } else {
                Err(format!("registre : {r:?}"))
            };
        }
        let v: Vec<u16> = run_value(&exe_path()?)?.encode_utf16().chain([0]).collect();
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            KEY,
            w!("Deckette"),
            REG_SZ.0,
            Some(v.as_ptr().cast()),
            (v.len() * 2) as u32,
        )
        .ok()
        .map_err(|e| format!("registre : {e}"))
    }
}

#[cfg(not(windows))]
pub fn set(on: bool) -> Result<(), String> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .ok_or("HOME absent")?;
    let (path, content) = if cfg!(target_os = "macos") {
        (
            home.join("Library/LaunchAgents/fr.williamloree.deckette.plist"),
            plist(&exe_path()?),
        )
    } else {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        (
            base.join("autostart/deckette.desktop"),
            desktop_file(&exe_path()?),
        )
    };
    if !on {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    crate::config::write_atomic(&path, content?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_value_is_quoted() {
        assert_eq!(
            run_value(r"C:\Program Files\Deckette\deckette.exe").unwrap(),
            r#""C:\Program Files\Deckette\deckette.exe" --minimized"#
        );
        assert!(run_value("C:\\a\"b.exe").is_err());
        assert!(run_value("C:\\a\nb.exe").is_err());
    }

    #[test]
    fn desktop_exec_is_escaped() {
        let f = desktop_file("/home/w/My Apps/$x 100%/de\"ck`ette").unwrap();
        assert!(
            f.contains("Exec=\"/home/w/My Apps/\\\\$x 100%%/de\\\\\"ck\\\\`ette\" --minimized\n")
        );
        assert!(desktop_file("/a\nExec=evil").is_err());
    }

    #[test]
    fn plist_is_xml_escaped() {
        let p = plist("/Applications/A & B <x>.app/Contents/MacOS/deckette").unwrap();
        assert!(p.contains(
            "<string>/Applications/A &amp; B &lt;x&gt;.app/Contents/MacOS/deckette</string>"
        ));
    }
}
