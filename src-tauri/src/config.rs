//! config.json: pages, buttons, port, settings. Validation, atomic writes, export/import.

use crate::actions::Action;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 4650;
const MAX_FILE: usize = 1 << 20;
const MAX_PAGES: usize = 50;
const MAX_GRID: u8 = 10;
const MAX_TEXT: usize = 4096;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    pub port: u16,
    pub pages: Vec<Page>,
    pub settings: Settings,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub rows: u8,
    pub cols: u8,
    pub buttons: Vec<Button>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Button {
    pub id: String,
    pub row: u8,
    pub col: u8,
    pub label: String,
    pub icon: String,
    pub color: String,
    pub action: Action,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub autostart: bool,
    pub auto_update: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: 1,
            port: DEFAULT_PORT,
            pages: vec![Page {
                id: random_id(),
                name: "Page 1".into(),
                rows: 3,
                cols: 3,
                buttons: vec![],
            }],
            settings: Settings {
                autostart: true,
                auto_update: true,
            },
        }
    }
}

pub fn random_id() -> String {
    let mut b = [0u8; 8];
    rand::fill(&mut b);
    hex(&b)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn check_text(what: &str, s: &str, max: usize) -> Result<(), String> {
    if s.chars().count() > max {
        return Err(format!("{what} : trop long ({max} caractères au plus)"));
    }
    if s.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err(format!("{what} : caractère de contrôle interdit"));
    }
    Ok(())
}

fn check_id(s: &str) -> Result<(), String> {
    if s.is_empty() || s.len() > 32 || !s.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(format!("identifiant invalide : {s:?}"));
    }
    Ok(())
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "version de config non prise en charge : {}",
                self.version
            ));
        }
        if self.port < 1024 {
            return Err("le port doit être entre 1024 et 65535".into());
        }
        if self.pages.is_empty() || self.pages.len() > MAX_PAGES {
            return Err(format!("il faut entre 1 et {MAX_PAGES} pages"));
        }
        let mut ids = HashSet::new();
        for p in &self.pages {
            check_id(&p.id)?;
            if !ids.insert(p.id.as_str()) {
                return Err(format!("identifiant en double : {}", p.id));
            }
            check_text("nom de page", &p.name, 40)?;
            if !(1..=MAX_GRID).contains(&p.rows) || !(1..=MAX_GRID).contains(&p.cols) {
                return Err(format!(
                    "{} : grille de 1 à {MAX_GRID} lignes et colonnes",
                    p.name
                ));
            }
            let mut cells = HashSet::new();
            for b in &p.buttons {
                check_id(&b.id)?;
                if !ids.insert(b.id.as_str()) {
                    return Err(format!("identifiant en double : {}", b.id));
                }
                if b.row >= p.rows || b.col >= p.cols {
                    return Err(format!("{} : bouton hors de la grille", p.name));
                }
                if !cells.insert((b.row, b.col)) {
                    return Err(format!("{} : deux boutons sur la même case", p.name));
                }
                check_text("libellé", &b.label, 40)?;
                if b.icon.len() > 64 || !b.icon.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return Err(format!("icône invalide : {:?}", b.icon));
                }
                let c = b.color.as_bytes();
                if c.len() != 7 || c[0] != b'#' || !c[1..].iter().all(u8::is_ascii_hexdigit) {
                    return Err(format!("couleur invalide : {:?}", b.color));
                }
                b.action
                    .validate(|id| self.pages.iter().any(|p| p.id == id))?;
            }
        }
        Ok(())
    }

    /// Parses and validates untrusted JSON (import, or a config.json edited by hand).
    pub fn parse(bytes: &[u8]) -> Result<Config, String> {
        if bytes.len() > MAX_FILE {
            return Err("fichier trop gros (1 Mo au plus)".into());
        }
        let c: Config =
            serde_json::from_slice(bytes).map_err(|e| format!("fichier invalide : {e}"))?;
        c.validate()?;
        Ok(c)
    }
}

pub fn check_action_text(what: &str, s: &str) -> Result<(), String> {
    check_text(what, s, MAX_TEXT)
}

/// Per-OS config folder: %APPDATA%\deckette, ~/Library/Application Support/deckette, ~/.config/deckette.
pub fn dir() -> PathBuf {
    let home = || {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
    };
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_default()
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"))
    };
    base.join("deckette")
}

/// Temp file + rename, so a crash never leaves a half-written file. Owner-only on Unix.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        let mut b = std::fs::DirBuilder::new();
        b.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(parent).map_err(|e| e.to_string())?;
    }
    // Unique name: two writers never share a temp file; created owner-only from the start.
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", random_id()));
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let r = o
        .open(&tmp)
        .and_then(|mut f| f.write_all(data).and_then(|_| f.sync_all()))
        .and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("écriture de {}: {e}", path.display()));
    }
    Ok(())
}

pub fn load(dir: &Path) -> Result<Config, String> {
    match std::fs::read(dir.join("config.json")) {
        Ok(b) => Config::parse(&b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn save(dir: &Path, c: &Config) -> Result<(), String> {
    c.validate()?;
    let json = serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?;
    write_atomic(&dir.join("config.json"), &json)
}

/// Validates the file before anything is touched; keeps config.json.bak.
/// Replaces config.json with an already parsed config; keeps config.json.bak.
pub fn import(dir: &Path, c: &Config) -> Result<(), String> {
    c.validate()?;
    let cur = dir.join("config.json");
    if cur.exists() {
        std::fs::copy(&cur, dir.join("config.json.bak")).map_err(|e| e.to_string())?;
    }
    save(dir, c)
}

/// Actions of an imported file that run something on the PC, one line each, for the user to
/// confirm before the import is applied.
pub fn risky_actions(c: &Config) -> Vec<String> {
    c.pages
        .iter()
        .flat_map(|p| p.buttons.iter().map(move |b| (p, b)))
        .filter_map(|(p, b)| {
            let what = match &b.action {
                Action::Command { command } => format!("commande : {command}"),
                Action::Launch { path, args } => format!("lance : {path} {}", args.join(" ")),
                Action::Open { target } => format!("ouvre : {target}"),
                _ => return None,
            };
            let what: String = what.trim().chars().take(200).collect();
            Some(format!("{} / {} → {what}", p.name, b.label))
        })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::actions::{MediaKey, VolumeOp};

    pub fn sample() -> Config {
        let mut c = Config::default();
        c.pages[0].id = "p1".into();
        c.pages[0].buttons = vec![
            Button {
                id: "b1".into(),
                row: 0,
                col: 0,
                label: "Pause".into(),
                icon: "Play".into(),
                color: "#22c55e".into(),
                action: Action::Media {
                    key: MediaKey::PlayPause,
                },
            },
            Button {
                id: "b2".into(),
                row: 1,
                col: 2,
                label: "Vol +".into(),
                icon: "Volume2".into(),
                color: "#3b82f6".into(),
                action: Action::Volume {
                    op: VolumeOp::Up,
                    value: 5,
                },
            },
        ];
        c
    }

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("deckette-test-{name}-{}", random_id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn export_delete_import_roundtrip() {
        let d = tmp_dir("roundtrip");
        let c = sample();
        save(&d, &c).unwrap();
        let exported = serde_json::to_vec_pretty(&c).unwrap();
        std::fs::remove_file(d.join("config.json")).unwrap();
        assert_eq!(load(&d).unwrap().pages[0].buttons.len(), 0);
        let parsed = Config::parse(&exported).unwrap();
        import(&d, &parsed).unwrap();
        assert_eq!(parsed, c);
        assert_eq!(load(&d).unwrap(), c);
    }

    #[test]
    fn invalid_import_leaves_config_untouched() {
        let d = tmp_dir("invalid");
        let c = sample();
        save(&d, &c).unwrap();
        let before = std::fs::read(d.join("config.json")).unwrap();
        for bad in [
            &b"not json"[..],
            br#"{"version":2,"port":4650,"pages":[],"settings":{"autostart":true,"autoUpdate":true}}"#,
            br#"{"version":1,"port":4650,"pages":[],"settings":{"autostart":true,"autoUpdate":true}}"#,
            br#"{"version":1,"port":80,"pages":[{"id":"a","name":"x","rows":1,"cols":1,"buttons":[]}],"settings":{"autostart":true,"autoUpdate":true}}"#,
            br#"{"version":1,"port":4650,"pages":[{"id":"a","name":"x","rows":11,"cols":1,"buttons":[]}],"settings":{"autostart":true,"autoUpdate":true}}"#,
            br##"{"version":1,"port":4650,"pages":[{"id":"a","name":"x","rows":1,"cols":1,"buttons":[{"id":"b","row":0,"col":0,"label":"","icon":"X","color":"#000000","action":{"type":"rm -rf"}}]}],"settings":{"autostart":true,"autoUpdate":true}}"##,
        ] {
            assert!(Config::parse(bad).is_err(), "{}", String::from_utf8_lossy(bad));
        }
        assert_eq!(std::fs::read(d.join("config.json")).unwrap(), before);
        assert!(!d.join("config.json.bak").exists());
    }

    #[test]
    fn risky_actions_are_listed() {
        let mut c = sample();
        assert!(risky_actions(&c).is_empty());
        c.pages[0].buttons[0].action = Action::Command {
            command: "del /q C:/x".into(),
        };
        c.pages[0].buttons[1].action = Action::Open {
            target: "https://example.org".into(),
        };
        let r = risky_actions(&c);
        assert_eq!(r.len(), 2);
        assert!(r[0].contains("commande : del /q"));
        assert!(r[1].contains("ouvre : https://example.org"));
    }

    #[test]
    fn atomic_write_leaves_no_temp_file() {
        let d = tmp_dir("atomic");
        write_atomic(&d.join("a.json"), b"1").unwrap();
        write_atomic(&d.join("a.json"), b"2").unwrap();
        assert_eq!(std::fs::read(d.join("a.json")).unwrap(), b"2");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
    }

    #[test]
    fn validation_rules() {
        let mut c = sample();
        c.pages[0].buttons[1].row = 0;
        c.pages[0].buttons[1].col = 0;
        assert!(c.validate().unwrap_err().contains("même case"));
        let mut c = sample();
        c.pages[0].buttons[0].color = "red".into();
        assert!(c.validate().is_err());
        let mut c = sample();
        c.pages[0].buttons[0].row = 3;
        assert!(c.validate().is_err());
        let mut c = sample();
        c.pages[0].buttons[1].id = "b1".into();
        assert!(c.validate().is_err());
        let mut c = sample();
        c.pages[0].buttons[0].action = Action::Page {
            page: "nope".into(),
        };
        assert!(c.validate().is_err());
        assert!(Config::parse(&vec![b' '; MAX_FILE + 1]).is_err());
    }
}
