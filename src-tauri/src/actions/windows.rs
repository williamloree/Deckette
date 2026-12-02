//! Windows: Core Audio for volume, Win32 for windows, lock and ShellExecute, PrintWindow for
//! --screenshot.

use super::{Native, VolumeState};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, PWSTR, w};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn endpoint() -> Result<IAudioEndpointVolume, String> {
    unsafe {
        // Already initialised on this thread is fine (S_FALSE / RPC_E_CHANGED_MODE).
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let dev = en
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|_| "aucune sortie audio".to_string())?;
        dev.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())
    }
}

pub fn get_volume() -> Result<VolumeState, String> {
    let v = endpoint()?;
    unsafe {
        let level = v.GetMasterVolumeLevelScalar().map_err(|e| e.to_string())?;
        let muted = v.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(VolumeState {
            level: (level * 100.0).round().clamp(0.0, 100.0) as u8,
            muted,
        })
    }
}

pub fn set_volume(level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    let v = endpoint()?;
    unsafe {
        if let Some(l) = level {
            v.SetMasterVolumeLevelScalar(l.min(100) as f32 / 100.0, std::ptr::null())
                .map_err(|e| e.to_string())?;
        }
        if let Some(m) = muted {
            v.SetMute(m, std::ptr::null()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn shell_open(target: &str) -> Result<(), String> {
    let t = wide(target);
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(t.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("impossible d'ouvrir {target}"))
    }
}

fn foreground() -> Result<HWND, String> {
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() {
        Err("aucune fenêtre active".into())
    } else {
        Ok(h)
    }
}

/// "firefox", "firefox.exe", "Firefox.EXE" all match firefox.exe.
pub fn same_process(exe_path: &str, wanted: &str) -> bool {
    let file = exe_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    let wanted = wanted.trim().to_lowercase();
    !wanted.is_empty() && (file == wanted || file.strip_suffix(".exe") == Some(wanted.as_str()))
}

fn process_path(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

struct Search {
    name: String,
    found: Option<HWND>,
}

unsafe extern "system" fn find_window(hwnd: HWND, lp: LPARAM) -> BOOL {
    let s = unsafe { &mut *(lp.0 as *mut Search) };
    let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
    let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
    let titled = unsafe { GetWindowTextLengthW(hwnd) } > 0;
    if visible && !owned && titled && process_path(hwnd).is_some_and(|p| same_process(&p, &s.name))
    {
        s.found = Some(hwnd);
        return false.into();
    }
    TRUE
}

pub fn native(n: Native) -> Result<(), String> {
    unsafe {
        match n {
            Native::Lock => LockWorkStation().map_err(|e| e.to_string()),
            Native::Minimize => {
                let _ = ShowWindow(foreground()?, SW_MINIMIZE);
                Ok(())
            }
            Native::Maximize => {
                let _ = ShowWindow(foreground()?, SW_MAXIMIZE);
                Ok(())
            }
            Native::Close => PostMessageW(Some(foreground()?), WM_CLOSE, WPARAM(0), LPARAM(0))
                .map_err(|e| e.to_string()),
            Native::Focus(name) => {
                let mut s = Search {
                    name: name.clone(),
                    found: None,
                };
                let _ = EnumWindows(Some(find_window), LPARAM(&mut s as *mut Search as isize));
                let h = s.found.ok_or(format!("aucune fenêtre pour {name}"))?;
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                // Windows only lets the foreground process give focus away; a synthetic Alt
                // press lifts that lock for us.
                let _ = super::press_keys(&[enigo::Key::Alt]);
                if SetForegroundWindow(h).as_bool() {
                    Ok(())
                } else {
                    Err(format!("{name} n'a pas pu passer au premier plan"))
                }
            }
        }
    }
}

/// Captures a window (WebView2 included) as RGBA.
pub fn capture(hwnd: HWND) -> Result<(u32, u32, Vec<u8>), String> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).map_err(|e| e.to_string())?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return Err("fenêtre vide".into());
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp.into());
        // PW_RENDERFULLCONTENT: needed for GPU-composited content such as WebView2.
        let ok = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(
            dc,
            bmp,
            0,
            h as u32,
            Some(px.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        if !ok || lines == 0 {
            return Err("PrintWindow a échoué".into());
        }
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        Ok((w as u32, h as u32, px))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_match() {
        assert!(same_process(
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            "firefox"
        ));
        assert!(same_process(r"C:\x\Firefox.EXE", "firefox.exe"));
        assert!(!same_process(r"C:\x\firefoxx.exe", "firefox"));
        assert!(!same_process(r"C:\x\a.exe", ""));
    }

    /// Real Core Audio round trip: cargo test volume_roundtrip -- --ignored
    #[test]
    #[ignore]
    fn volume_roundtrip() {
        let v = get_volume().unwrap();
        set_volume(Some(v.level), Some(v.muted)).unwrap();
        assert_eq!(get_volume().unwrap(), v);
    }
}
