//! Linux: wpctl (PipeWire) or pactl (PulseAudio) for volume, wmctrl/xdotool for windows (X11).
//! Pure builders/parsers compile everywhere (tested on any host); the runners only on Linux.

use super::{Plan, VolumeState, WindowOp, run};

pub fn window_plan(op: WindowOp, process: &str) -> Plan {
    match op {
        WindowOp::Minimize => run("xdotool", &["getactivewindow", "windowminimize"]),
        WindowOp::Maximize => run(
            "wmctrl",
            &["-r", ":ACTIVE:", "-b", "add,maximized_vert,maximized_horz"],
        ),
        WindowOp::Close => run("wmctrl", &["-c", ":ACTIVE:"]),
        WindowOp::Focus => run("wmctrl", &["-x", "-a", process.trim()]),
        WindowOp::ShowDesktop => run("wmctrl", &["-k", "on"]),
    }
}

/// `wpctl get-volume @DEFAULT_AUDIO_SINK@` -> "Volume: 0.45 [MUTED]".
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn parse_wpctl(out: &str) -> Result<VolumeState, String> {
    let v = out
        .trim()
        .strip_prefix("Volume:")
        .and_then(|r| r.split_whitespace().next())
        .and_then(|n| n.parse::<f32>().ok())
        .ok_or("sortie de wpctl illisible")?;
    Ok(VolumeState {
        level: (v * 100.0).round().clamp(0.0, 100.0) as u8,
        muted: out.contains("[MUTED]"),
    })
}

/// `pactl get-sink-volume` -> "Volume: front-left: 29491 /  45% / -20.81 dB, ..."; `get-sink-mute` -> "Mute: yes".
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn parse_pactl(volume: &str, mute: &str) -> Result<VolumeState, String> {
    let level = volume
        .split('/')
        .map(str::trim)
        .find_map(|p| p.strip_suffix('%')?.parse::<u16>().ok())
        .ok_or("sortie de pactl illisible")?;
    Ok(VolumeState {
        level: level.min(100) as u8,
        muted: mute.trim() == "Mute: yes",
    })
}

/// Argument lists for setting volume/mute: (wpctl, pactl).
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub fn set_args(level: Option<u8>, muted: Option<bool>) -> Vec<(Vec<String>, Vec<String>)> {
    let mut v = Vec::new();
    if let Some(l) = level {
        let l = l.min(100);
        v.push((
            vec![
                "set-volume".into(),
                "@DEFAULT_AUDIO_SINK@".into(),
                format!("{:.2}", l as f32 / 100.0),
            ],
            vec![
                "set-sink-volume".into(),
                "@DEFAULT_SINK@".into(),
                format!("{l}%"),
            ],
        ));
    }
    if let Some(m) = muted {
        let m = if m { "1" } else { "0" };
        v.push((
            vec!["set-mute".into(), "@DEFAULT_AUDIO_SINK@".into(), m.into()],
            vec!["set-sink-mute".into(), "@DEFAULT_SINK@".into(), m.into()],
        ));
    }
    v
}

#[cfg(not(any(windows, target_os = "macos")))]
fn out(program: &str, args: &[&str]) -> Result<String, std::io::Error> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let o = super::command(program, &args).output()?;
    if !o.status.success() {
        return Err(std::io::Error::other(
            String::from_utf8_lossy(&o.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn get_volume() -> Result<VolumeState, String> {
    match out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
        Ok(o) => parse_wpctl(&o),
        Err(_) => {
            let v = out("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]);
            let m = out("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]);
            match (v, m) {
                (Ok(v), Ok(m)) => parse_pactl(&v, &m),
                _ => Err("ni wpctl (PipeWire) ni pactl (PulseAudio) n'ont répondu".into()),
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn set_volume(level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    for (wp, pa) in set_args(level, muted) {
        let wp: Vec<&str> = wp.iter().map(String::as_str).collect();
        let pa: Vec<&str> = pa.iter().map(String::as_str).collect();
        if out("wpctl", &wp).is_err() {
            out("pactl", &pa).map_err(|e| format!("pactl : {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsers() {
        assert_eq!(
            parse_wpctl("Volume: 0.45\n").unwrap(),
            VolumeState {
                level: 45,
                muted: false
            }
        );
        assert_eq!(
            parse_wpctl("Volume: 1.30 [MUTED]").unwrap(),
            VolumeState {
                level: 100,
                muted: true
            }
        );
        assert!(parse_wpctl("nope").is_err());
        assert_eq!(
            parse_pactl("Volume: front-left: 29491 /  45% / -20.81 dB,   front-right: 29491 /  45% / -20.81 dB", "Mute: yes").unwrap(),
            VolumeState { level: 45, muted: true }
        );
        assert!(parse_pactl("garbage", "Mute: no").is_err());
    }

    #[test]
    fn setters_and_windows() {
        let a = set_args(Some(30), Some(false));
        assert_eq!(a[0].0, vec!["set-volume", "@DEFAULT_AUDIO_SINK@", "0.30"]);
        assert_eq!(a[0].1, vec!["set-sink-volume", "@DEFAULT_SINK@", "30%"]);
        assert_eq!(a[1].1, vec!["set-sink-mute", "@DEFAULT_SINK@", "0"]);
        match window_plan(WindowOp::Focus, "firefox; rm -rf ~") {
            Plan::Run { program, args, .. } => {
                assert_eq!(program, "wmctrl");
                assert_eq!(args.last().unwrap(), "firefox; rm -rf ~");
            }
            p => panic!("{p:?}"),
        }
    }
}
