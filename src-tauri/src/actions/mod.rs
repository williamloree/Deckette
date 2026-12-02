//! Button actions: model, availability per OS, translation into a system call (`plan`, pure
//! and tested for every OS on any host), then execution.

pub mod linux;
pub mod macos;
#[cfg(windows)]
pub mod windows;

use crate::config::check_action_text;
use enigo::Key;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Volume {
        op: VolumeOp,
        #[serde(default)]
        value: u8,
    },
    Media {
        key: MediaKey,
    },
    Launch {
        path: String,
        #[serde(default)]
        args: Vec<String>,
    },
    Open {
        target: String,
    },
    Keys {
        combo: String,
    },
    Text {
        text: String,
    },
    /// The phone sends the text (keyboard dictation); typed like `Text`.
    Dictation {
        #[serde(default)]
        enter: bool,
    },
    Command {
        command: String,
    },
    Window {
        op: WindowOp,
        #[serde(default)]
        process: String,
    },
    Lock {},
    Page {
        page: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum VolumeOp {
    Up,
    Down,
    Set,
    Mute,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum WindowOp {
    Minimize,
    Maximize,
    Close,
    Focus,
    ShowDesktop,
}

impl Action {
    pub fn validate(&self, page_exists: impl Fn(&str) -> bool) -> Result<(), String> {
        match self {
            Action::Volume { value, .. } if *value > 100 => Err("volume : 0 à 100".into()),
            Action::Launch { path, args } => {
                check_action_text("chemin", path)?;
                if path.trim().is_empty() {
                    return Err("chemin vide".into());
                }
                if args.len() > 32 {
                    return Err("32 arguments au plus".into());
                }
                args.iter()
                    .try_for_each(|a| check_action_text("argument", a))
            }
            Action::Open { target: s } | Action::Command { command: s } => {
                check_action_text("cible", s)?;
                if s.trim().is_empty() {
                    return Err("champ vide".into());
                }
                Ok(())
            }
            Action::Keys { combo } => parse_combo(combo).map(|_| ()),
            Action::Text { text } => check_action_text("texte", text),
            Action::Window { op, process } => {
                check_action_text("processus", process)?;
                if *op == WindowOp::Focus && process.trim().is_empty() {
                    return Err("nom de processus manquant".into());
                }
                Ok(())
            }
            Action::Page { page } if !page_exists(page) => Err("page cible introuvable".into()),
            _ => Ok(()),
        }
    }
}

/// What the running system can do, detected once at startup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Os {
    Windows,
    Macos,
    Linux {
        wayland: bool,
        wmctrl: bool,
        xdotool: bool,
    },
}

impl Os {
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            let has = |p: &str| {
                std::env::var_os("PATH")
                    .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(p).is_file()))
            };
            Os::Linux {
                wayland: std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland"),
                wmctrl: has("wmctrl"),
                xdotool: has("xdotool"),
            }
        }
    }
}

/// Why an action cannot run here, or None.
pub fn unavailable(a: &Action, os: Os) -> Option<&'static str> {
    let Os::Linux {
        wayland,
        wmctrl,
        xdotool,
    } = os
    else {
        return None;
    };
    match a {
        Action::Keys { .. }
        | Action::Text { .. }
        | Action::Dictation { .. }
        | Action::Media { .. }
            if wayland =>
        {
            Some("non disponible sur ce système (Wayland)")
        }
        Action::Window { .. } if wayland => Some("non disponible sur ce système (Wayland)"),
        Action::Window {
            op: WindowOp::Minimize,
            ..
        } if !xdotool => Some("non disponible sur ce système (installe xdotool)"),
        Action::Window { op, .. } if *op != WindowOp::Minimize && !wmctrl => {
            Some("non disponible sur ce système (installe wmctrl)")
        }
        _ => None,
    }
}

/// Windows-only calls made through Win32.
#[derive(Debug, PartialEq)]
pub enum Native {
    Minimize,
    Maximize,
    Close,
    Focus(String),
    Lock,
}

/// The system call an action turns into.
#[derive(Debug, PartialEq)]
pub enum Plan {
    Volume(VolumeOp, u8),
    Keys(Vec<Key>),
    /// Typed text; `\n` becomes Enter, and Enter again at the end if `enter`.
    Text {
        text: String,
        enter: bool,
    },
    /// `wait`: shell command semantics (exit code checked, 30 s timeout).
    Run {
        program: String,
        args: Vec<String>,
        wait: bool,
    },
    ShellOpen(String),
    Native(Native),
    Page(String),
}

fn run(program: &str, args: &[&str]) -> Plan {
    Plan::Run {
        program: program.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        wait: false,
    }
}

pub const DICTATION_MAX: usize = 2000;

/// Dictated text from the phone: at most 2000 characters, control characters dropped except
/// `\n` (typed as Enter). Never interpreted as keys or commands.
pub fn clean_dictation(text: &str) -> Result<String, String> {
    if text.chars().count() > DICTATION_MAX {
        return Err(format!(
            "texte trop long ({DICTATION_MAX} caractères au plus)"
        ));
    }
    Ok(text
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect())
}

/// Plan for a dictation button with the text the phone sent.
pub fn plan_dictation(a: &Action, text: &str, os: Os) -> Result<Plan, String> {
    let Action::Dictation { enter } = a else {
        return Err("ce bouton n'est pas une dictée".into());
    };
    if let Some(why) = unavailable(a, os) {
        return Err(why.into());
    }
    Ok(Plan::Text {
        text: clean_dictation(text)?,
        enter: *enter,
    })
}

pub fn plan(a: &Action, os: Os) -> Result<Plan, String> {
    if let Some(why) = unavailable(a, os) {
        return Err(why.into());
    }
    Ok(match a {
        Action::Volume { op, value } => Plan::Volume(*op, *value),
        Action::Media { key } => Plan::Keys(vec![match key {
            MediaKey::PlayPause => Key::MediaPlayPause,
            MediaKey::Next => Key::MediaNextTrack,
            MediaKey::Previous => Key::MediaPrevTrack,
        }]),
        Action::Keys { combo } => Plan::Keys(parse_combo(combo)?),
        Action::Text { text } => Plan::Text {
            text: text.clone(),
            enter: false,
        },
        Action::Dictation { .. } => {
            return Err("bouton de dictée : le texte se dicte depuis le téléphone".into());
        }
        Action::Page { page } => Plan::Page(page.clone()),
        Action::Launch { path, args } => {
            if os == Os::Macos && path.trim_end_matches('/').ends_with(".app") {
                let mut a = vec!["-a".to_string(), path.clone()];
                if !args.is_empty() {
                    a.push("--args".into());
                    a.extend(args.iter().cloned());
                }
                Plan::Run {
                    program: "open".into(),
                    args: a,
                    wait: false,
                }
            } else {
                Plan::Run {
                    program: path.clone(),
                    args: args.clone(),
                    wait: false,
                }
            }
        }
        Action::Open { target } => match os {
            Os::Windows => Plan::ShellOpen(target.clone()),
            Os::Macos => run("open", &[target]),
            Os::Linux { .. } => run("xdg-open", &[target]),
        },
        Action::Command { command } => {
            let (program, flag) = if os == Os::Windows {
                ("cmd", "/C")
            } else {
                ("sh", "-c")
            };
            Plan::Run {
                program: program.into(),
                args: vec![flag.into(), command.clone()],
                wait: true,
            }
        }
        Action::Lock {} => match os {
            Os::Windows => Plan::Native(Native::Lock),
            Os::Macos => run("pmset", &["displaysleepnow"]),
            Os::Linux { .. } => run("loginctl", &["lock-session"]),
        },
        Action::Window { op, process } => match os {
            Os::Windows => match op {
                WindowOp::Minimize => Plan::Native(Native::Minimize),
                WindowOp::Maximize => Plan::Native(Native::Maximize),
                WindowOp::Close => Plan::Native(Native::Close),
                WindowOp::Focus => Plan::Native(Native::Focus(process.trim().into())),
                WindowOp::ShowDesktop => Plan::Keys(vec![Key::Meta, Key::Unicode('d')]),
            },
            Os::Macos => run("osascript", &["-e", &macos::window_script(*op, process)]),
            Os::Linux { .. } => linux::window_plan(*op, process),
        },
    })
}

/// "Ctrl+Shift+M" -> keys pressed in order, released in reverse.
pub fn parse_combo(s: &str) -> Result<Vec<Key>, String> {
    let keys = s
        .split('+')
        .map(|p| {
            let p = p.trim();
            let lower = p.to_lowercase();
            Ok(match lower.as_str() {
                "ctrl" | "control" | "ctl" => Key::Control,
                "shift" | "maj" => Key::Shift,
                "alt" | "option" | "opt" => Key::Alt,
                "win" | "windows" | "cmd" | "command" | "meta" | "super" => Key::Meta,
                "enter" | "entrée" | "entree" | "return" => Key::Return,
                "esc" | "escape" | "échap" | "echap" => Key::Escape,
                "tab" => Key::Tab,
                "space" | "espace" => Key::Space,
                "backspace" => Key::Backspace,
                "delete" | "del" | "suppr" => Key::Delete,
                "home" => Key::Home,
                "end" | "fin" => Key::End,
                "pageup" => Key::PageUp,
                "pagedown" => Key::PageDown,
                "up" | "haut" => Key::UpArrow,
                "down" | "bas" => Key::DownArrow,
                "left" | "gauche" => Key::LeftArrow,
                "right" | "droite" => Key::RightArrow,
                "plus" => Key::Unicode('+'),
                f if f.len() >= 2 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => {
                    match f[1..].parse::<u8>().unwrap_or(0) {
                        1 => Key::F1,
                        2 => Key::F2,
                        3 => Key::F3,
                        4 => Key::F4,
                        5 => Key::F5,
                        6 => Key::F6,
                        7 => Key::F7,
                        8 => Key::F8,
                        9 => Key::F9,
                        10 => Key::F10,
                        11 => Key::F11,
                        12 => Key::F12,
                        _ => return Err(format!("touche inconnue : {p}")),
                    }
                }
                _ => {
                    let mut chars = lower.chars();
                    match (chars.next(), chars.next()) {
                        (Some(c), None) if !c.is_control() && c != ' ' => Key::Unicode(c),
                        _ => return Err(format!("touche inconnue : {p:?}")),
                    }
                }
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if keys.is_empty() || keys.len() > 6 {
        return Err("combinaison de 1 à 6 touches".into());
    }
    Ok(keys)
}

pub fn new_level(op: VolumeOp, value: u8, current: u8) -> u8 {
    match op {
        VolumeOp::Up => current.saturating_add(value).min(100),
        VolumeOp::Down => current.saturating_sub(value),
        VolumeOp::Set => value.min(100),
        VolumeOp::Mute => current,
    }
}

/// Volume level 0-100 and mute state.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct VolumeState {
    pub level: u8,
    pub muted: bool,
}

pub fn get_volume() -> Result<VolumeState, String> {
    #[cfg(windows)]
    return windows::get_volume();
    #[cfg(target_os = "macos")]
    return macos::get_volume();
    #[cfg(not(any(windows, target_os = "macos")))]
    return linux::get_volume();
}

pub fn set_volume(level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    #[cfg(windows)]
    return windows::set_volume(level, muted);
    #[cfg(target_os = "macos")]
    return macos::set_volume(level, muted);
    #[cfg(not(any(windows, target_os = "macos")))]
    return linux::set_volume(level, muted);
}

fn enigo() -> Result<enigo::Enigo, String> {
    enigo::Enigo::new(&enigo::Settings::default()).map_err(|e| {
        if cfg!(target_os = "macos") {
            format!(
                "autorise Deckette dans Réglages Système > Confidentialité > Accessibilité ({e})"
            )
        } else {
            format!("clavier indisponible : {e}")
        }
    })
}

fn press_keys(keys: &[Key]) -> Result<(), String> {
    use enigo::{Direction, Keyboard};
    let mut e = enigo()?;
    let err = |x: enigo::InputError| format!("clavier : {x}");
    let (last, mods) = keys.split_last().ok_or("aucune touche")?;
    for k in mods {
        e.key(*k, Direction::Press).map_err(err)?;
    }
    let r = e.key(*last, Direction::Click).map_err(err);
    for k in mods.iter().rev() {
        let _ = e.key(*k, Direction::Release);
    }
    r
}

pub fn command(program: &str, args: &[String]) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

fn spawn_err(program: &str, e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        format!("introuvable : {program}")
    } else {
        format!("{program} : {e}")
    }
}

const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

/// Runs a plan. Blocking: call from a blocking thread. Page plans are handled by the phone.
pub fn execute(p: Plan) -> Result<(), String> {
    match p {
        Plan::Page(_) => Ok(()),
        Plan::Keys(k) => press_keys(&k),
        Plan::Text { text, enter } => {
            use enigo::{Direction, Keyboard};
            let mut e = enigo()?;
            let err = |x: enigo::InputError| format!("clavier : {x}");
            for (i, line) in text.split('\n').enumerate() {
                if i > 0 {
                    e.key(Key::Return, Direction::Click).map_err(err)?;
                }
                if !line.is_empty() {
                    e.text(line).map_err(err)?;
                }
            }
            if enter {
                e.key(Key::Return, Direction::Click).map_err(err)?;
            }
            Ok(())
        }
        Plan::Volume(op, value) => {
            if op == VolumeOp::Mute {
                let cur = get_volume()?;
                return set_volume(None, Some(!cur.muted));
            }
            let cur = get_volume()?;
            set_volume(Some(new_level(op, value, cur.level)), None)
        }
        Plan::Run {
            program,
            args,
            wait,
        } => {
            let mut c = command(&program, &args);
            c.stdin(std::process::Stdio::null());
            if !wait {
                c.stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                return c.spawn().map(|_| ()).map_err(|e| spawn_err(&program, e));
            }
            c.stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            let mut child = c.spawn().map_err(|e| spawn_err(&program, e))?;
            let start = std::time::Instant::now();
            loop {
                match child.try_wait().map_err(|e| e.to_string())? {
                    Some(s) if s.success() => return Ok(()),
                    Some(s) => {
                        return Err(format!(
                            "code de sortie {}",
                            s.code().map_or("?".into(), |c| c.to_string())
                        ));
                    }
                    None if start.elapsed() > COMMAND_TIMEOUT => {
                        let _ = child.kill();
                        return Err("délai de 30 s dépassé".into());
                    }
                    None => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        }
        #[cfg(windows)]
        Plan::ShellOpen(t) => windows::shell_open(&t),
        #[cfg(windows)]
        Plan::Native(n) => windows::native(n),
        #[cfg(not(windows))]
        Plan::ShellOpen(_) | Plan::Native(_) => Err("non disponible sur ce système".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X11: Os = Os::Linux {
        wayland: false,
        wmctrl: true,
        xdotool: true,
    };
    const WAYLAND: Os = Os::Linux {
        wayland: true,
        wmctrl: true,
        xdotool: true,
    };
    const ALL: [Os; 3] = [Os::Windows, Os::Macos, X11];

    fn run_of(p: Plan) -> (String, Vec<String>, bool) {
        match p {
            Plan::Run {
                program,
                args,
                wait,
            } => (program, args, wait),
            other => panic!("expected Run, got {other:?}"),
        }
    }

    #[test]
    fn serde_shape() {
        let a: Action = serde_json::from_str(r#"{"type":"volume","op":"set","value":40}"#).unwrap();
        assert_eq!(
            a,
            Action::Volume {
                op: VolumeOp::Set,
                value: 40
            }
        );
        let a: Action = serde_json::from_str(r#"{"type":"lock"}"#).unwrap();
        assert_eq!(a, Action::Lock {});
        assert!(serde_json::from_str::<Action>(r#"{"type":"lock","cmd":"x"}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"type":"exec"}"#).is_err());
    }

    #[test]
    fn volume_plan_and_levels() {
        for os in ALL {
            assert_eq!(
                plan(
                    &Action::Volume {
                        op: VolumeOp::Up,
                        value: 5
                    },
                    os
                )
                .unwrap(),
                Plan::Volume(VolumeOp::Up, 5)
            );
        }
        assert_eq!(new_level(VolumeOp::Up, 5, 98), 100);
        assert_eq!(new_level(VolumeOp::Down, 5, 3), 0);
        assert_eq!(new_level(VolumeOp::Set, 42, 3), 42);
        assert_eq!(new_level(VolumeOp::Set, 200, 3), 100);
        assert_eq!(new_level(VolumeOp::Mute, 0, 30), 30);
    }

    #[test]
    fn media_keys() {
        for os in ALL {
            assert_eq!(
                plan(
                    &Action::Media {
                        key: MediaKey::Next
                    },
                    os
                )
                .unwrap(),
                Plan::Keys(vec![Key::MediaNextTrack])
            );
        }
        assert!(
            plan(
                &Action::Media {
                    key: MediaKey::PlayPause
                },
                WAYLAND
            )
            .is_err()
        );
    }

    #[test]
    fn combos() {
        assert_eq!(
            parse_combo("Ctrl+Shift+M").unwrap(),
            vec![Key::Control, Key::Shift, Key::Unicode('m')]
        );
        assert_eq!(
            parse_combo("Win+D").unwrap(),
            vec![Key::Meta, Key::Unicode('d')]
        );
        assert_eq!(parse_combo("alt + F4").unwrap(), vec![Key::Alt, Key::F4]);
        assert_eq!(
            parse_combo("Ctrl+plus").unwrap(),
            vec![Key::Control, Key::Unicode('+')]
        );
        assert!(parse_combo("Ctrl+").is_err());
        assert!(parse_combo("Ctrl+Banane").is_err());
        assert!(parse_combo("F13").is_err());
        assert!(parse_combo("a+b+c+d+e+f+g").is_err());
        assert_eq!(
            plan(
                &Action::Keys {
                    combo: "Ctrl+C".into()
                },
                Os::Windows
            )
            .unwrap(),
            Plan::Keys(vec![Key::Control, Key::Unicode('c')])
        );
        assert!(
            plan(
                &Action::Keys {
                    combo: "Ctrl+C".into()
                },
                WAYLAND
            )
            .is_err()
        );
        assert_eq!(
            plan(
                &Action::Text {
                    text: "salut".into()
                },
                Os::Macos
            )
            .unwrap(),
            Plan::Text {
                text: "salut".into(),
                enter: false
            }
        );
    }

    #[test]
    fn launch_and_open() {
        let a = Action::Launch {
            path: r"C:\Apps\obs.exe".into(),
            args: vec!["--minimize-to-tray".into()],
        };
        assert_eq!(
            run_of(plan(&a, Os::Windows).unwrap()),
            (
                r"C:\Apps\obs.exe".into(),
                vec!["--minimize-to-tray".into()],
                false
            )
        );
        let a = Action::Launch {
            path: "/Applications/Safari.app".into(),
            args: vec!["x".into()],
        };
        assert_eq!(
            run_of(plan(&a, Os::Macos).unwrap()).1,
            vec!["-a", "/Applications/Safari.app", "--args", "x"]
        );
        let o = Action::Open {
            target: "https://example.org".into(),
        };
        assert_eq!(
            plan(&o, Os::Windows).unwrap(),
            Plan::ShellOpen("https://example.org".into())
        );
        assert_eq!(run_of(plan(&o, Os::Macos).unwrap()).0, "open");
        assert_eq!(
            run_of(plan(&o, X11).unwrap()),
            ("xdg-open".into(), vec!["https://example.org".into()], false)
        );
    }

    #[test]
    fn shell_command() {
        let a = Action::Command {
            command: "echo hi".into(),
        };
        assert_eq!(
            run_of(plan(&a, Os::Windows).unwrap()),
            ("cmd".into(), vec!["/C".into(), "echo hi".into()], true)
        );
        assert_eq!(
            run_of(plan(&a, X11).unwrap()),
            ("sh".into(), vec!["-c".into(), "echo hi".into()], true)
        );
    }

    #[test]
    fn command_exit_code_is_checked() {
        let ok = plan(
            &Action::Command {
                command: "exit 0".into(),
            },
            Os::current(),
        )
        .unwrap();
        assert!(execute(ok).is_ok());
        let ko = plan(
            &Action::Command {
                command: "exit 3".into(),
            },
            Os::current(),
        )
        .unwrap();
        assert_eq!(execute(ko).unwrap_err(), "code de sortie 3");
    }

    #[test]
    fn lock() {
        assert_eq!(
            plan(&Action::Lock {}, Os::Windows).unwrap(),
            Plan::Native(Native::Lock)
        );
        assert_eq!(
            run_of(plan(&Action::Lock {}, Os::Macos).unwrap()),
            ("pmset".into(), vec!["displaysleepnow".into()], false)
        );
        assert_eq!(
            run_of(plan(&Action::Lock {}, X11).unwrap()),
            ("loginctl".into(), vec!["lock-session".into()], false)
        );
    }

    #[test]
    fn windows_ops() {
        let w = |op, process: &str| Action::Window {
            op,
            process: process.into(),
        };
        assert_eq!(
            plan(&w(WindowOp::Minimize, ""), Os::Windows).unwrap(),
            Plan::Native(Native::Minimize)
        );
        assert_eq!(
            plan(&w(WindowOp::Maximize, ""), Os::Windows).unwrap(),
            Plan::Native(Native::Maximize)
        );
        assert_eq!(
            plan(&w(WindowOp::Close, ""), Os::Windows).unwrap(),
            Plan::Native(Native::Close)
        );
        assert_eq!(
            plan(&w(WindowOp::Focus, " firefox.exe "), Os::Windows).unwrap(),
            Plan::Native(Native::Focus("firefox.exe".into()))
        );
        assert_eq!(
            plan(&w(WindowOp::ShowDesktop, ""), Os::Windows).unwrap(),
            Plan::Keys(vec![Key::Meta, Key::Unicode('d')])
        );
        assert_eq!(
            run_of(plan(&w(WindowOp::Close, ""), Os::Macos).unwrap()).0,
            "osascript"
        );
        assert!(plan(&w(WindowOp::Close, ""), WAYLAND).is_err());
        let bare = Os::Linux {
            wayland: false,
            wmctrl: false,
            xdotool: false,
        };
        assert!(
            unavailable(&w(WindowOp::Close, ""), bare)
                .unwrap()
                .contains("wmctrl")
        );
        assert!(
            unavailable(&w(WindowOp::Minimize, ""), bare)
                .unwrap()
                .contains("xdotool")
        );
        assert!(unavailable(&Action::Lock {}, bare).is_none());
    }

    #[test]
    fn dictation() {
        let d = |enter| Action::Dictation { enter };
        assert_eq!(
            plan_dictation(&d(true), "Bonne journée !", Os::Windows).unwrap(),
            Plan::Text {
                text: "Bonne journée !".into(),
                enter: true
            }
        );
        assert_eq!(
            plan_dictation(&d(false), "a\r\nb\u{1b}[2J\tc\u{7}", X11).unwrap(),
            Plan::Text {
                text: "a\nb[2Jc".into(),
                enter: false
            }
        );
        let max = "é".repeat(DICTATION_MAX);
        assert!(plan_dictation(&d(false), &max, Os::Macos).is_ok());
        assert!(plan_dictation(&d(false), &format!("{max}x"), Os::Macos).is_err());
        // Only dictation buttons accept text; a dictation button cannot be pressed blind.
        assert!(plan_dictation(&Action::Lock {}, "x", Os::Windows).is_err());
        assert!(plan(&d(false), Os::Windows).is_err());
        assert!(plan_dictation(&d(false), "x", WAYLAND).is_err());
        let a: Action = serde_json::from_str(r#"{"type":"dictation"}"#).unwrap();
        assert_eq!(a, d(false));
    }

    #[test]
    fn page_is_phone_side() {
        assert_eq!(
            plan(&Action::Page { page: "p2".into() }, Os::Windows).unwrap(),
            Plan::Page("p2".into())
        );
        assert!(execute(Plan::Page("p2".into())).is_ok());
    }

    #[test]
    fn validation() {
        let yes = |_: &str| true;
        assert!(
            Action::Volume {
                op: VolumeOp::Set,
                value: 101
            }
            .validate(yes)
            .is_err()
        );
        assert!(
            Action::Command {
                command: "  ".into()
            }
            .validate(yes)
            .is_err()
        );
        assert!(
            Action::Window {
                op: WindowOp::Focus,
                process: "".into()
            }
            .validate(yes)
            .is_err()
        );
        assert!(
            Action::Keys {
                combo: "Ctrl+Zz".into()
            }
            .validate(yes)
            .is_err()
        );
        assert!(
            Action::Page { page: "x".into() }
                .validate(|_| false)
                .is_err()
        );
    }
}
