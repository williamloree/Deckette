//! macOS: osascript for volume and windows. Pure builders/parsers compile everywhere (tested on
//! any host); the runners only on macOS.

use super::{VolumeState, WindowOp};

/// AppleScript string literal: quotes and backslashes escaped, so a process name stays data.
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn window_script(op: WindowOp, process: &str) -> String {
    const FRONT: &str =
        "tell application \"System Events\" to tell (first process whose frontmost is true)";
    match op {
        WindowOp::Minimize => format!("{FRONT} to set value of attribute \"AXMinimized\" of front window to true"),
        WindowOp::Maximize => format!(
            "{FRONT} to click (first button of front window whose subrole is \"AXZoomButton\")"
        ),
        WindowOp::Close => format!(
            "{FRONT} to click (first button of front window whose subrole is \"AXCloseButton\")"
        ),
        WindowOp::Focus => format!(
            "tell application \"System Events\" to set frontmost of (first process whose name is {}) to true",
            quote(process.trim())
        ),
        WindowOp::ShowDesktop => "tell application \"System Events\" to set visible of (every process whose visible is true and frontmost is false) to false".into(),
    }
}

/// Parses `get volume settings`: "output volume:45, input volume:75, alert volume:100, output muted:false".
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse_volume(out: &str) -> Result<VolumeState, String> {
    let field = |name: &str| {
        out.split(',')
            .filter_map(|p| p.trim().split_once(':'))
            .find(|(k, _)| k.trim() == name)
            .map(|(_, v)| v.trim().to_string())
    };
    let level = field("output volume")
        .and_then(|v| v.parse::<u8>().ok())
        .ok_or("volume illisible (sortie audio sans réglage ?)")?;
    let muted = field("output muted").is_some_and(|v| v == "true");
    Ok(VolumeState {
        level: level.min(100),
        muted,
    })
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn set_script(level: Option<u8>, muted: Option<bool>) -> String {
    let mut s = Vec::new();
    if let Some(l) = level {
        s.push(format!("set volume output volume {}", l.min(100)));
    }
    if let Some(m) = muted {
        s.push(format!("set volume output muted {m}"));
    }
    s.join("\n")
}

#[cfg(target_os = "macos")]
fn osascript(script: &str) -> Result<String, String> {
    let out = super::command("osascript", &["-e".into(), script.into()])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(target_os = "macos")]
pub fn get_volume() -> Result<VolumeState, String> {
    parse_volume(&osascript("get volume settings")?)
}

#[cfg(target_os = "macos")]
pub fn set_volume(level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    osascript(&set_script(level, muted)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_parse() {
        assert_eq!(
            parse_volume(
                "output volume:45, input volume:75, alert volume:100, output muted:false\n"
            )
            .unwrap(),
            VolumeState {
                level: 45,
                muted: false
            }
        );
        assert!(parse_volume("output volume:missing value, output muted:missing value").is_err());
        assert!(
            parse_volume("output volume:12, output muted:true")
                .unwrap()
                .muted
        );
        assert_eq!(
            set_script(Some(30), Some(true)),
            "set volume output volume 30\nset volume output muted true"
        );
    }

    #[test]
    fn scripts() {
        assert!(window_script(WindowOp::Minimize, "").contains("AXMinimized"));
        assert!(window_script(WindowOp::Maximize, "").contains("AXZoomButton"));
        assert_eq!(
            window_script(WindowOp::Focus, "Evil\" to do shell script \"x"),
            "tell application \"System Events\" to set frontmost of (first process whose name is \"Evil\\\" to do shell script \\\"x\") to true"
        );
    }
}
