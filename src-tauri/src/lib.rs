mod actions;
mod auth;
mod autostart;
mod config;
mod net;
mod server;
mod updater;

use actions::{Action, MediaKey, VolumeOp, WindowOp};
use config::{Button, Config, Page};
use serde::Serialize;
use server::{Event, Shared, lock};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

static DEMO: AtomicBool = AtomicBool::new(false);

/// Errors go to deckette.log in the config folder (stderr only in demo, which writes nothing).
pub fn log(msg: &str) {
    eprintln!("{msg}");
    if DEMO.load(Ordering::Relaxed) {
        return;
    }
    use std::io::Write;
    let _ = std::fs::create_dir_all(config::dir());
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(config::dir().join("deckette.log"))
    {
        let _ = writeln!(f, "[{}] {msg}", auth::unix_now());
    }
}

struct Ui {
    demo: bool,
    view: String,
    screenshot: Option<PathBuf>,
    update: std::sync::Mutex<Option<String>>,
}

fn show_editor(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("editor") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    demo: bool,
    view: String,
    version: &'static str,
    os: &'static str,
    update: Option<String>,
}

#[tauri::command]
fn app_info(ui: State<'_, Ui>) -> AppInfo {
    AppInfo {
        demo: ui.demo,
        view: ui.view.clone(),
        version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        update: lock(&ui.update).clone(),
    }
}

#[tauri::command]
fn get_config(s: State<'_, Arc<Shared>>) -> Config {
    lock(&s.config).clone()
}

#[tauri::command]
fn save_pages(s: State<'_, Arc<Shared>>, pages: Vec<Page>) -> Result<(), String> {
    // Held from read to replace: two saves never interleave.
    let mut c = lock(&s.config);
    let mut next = c.clone();
    next.pages = pages;
    next.validate()?;
    if !s.demo {
        config::save(&s.dir, &next)?;
    }
    *c = next;
    drop(c);
    let _ = s.events.send(Event::Config);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Device {
    id: String,
    device: String,
    last_seen: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    port: u16,
    addresses: Vec<net::Address>,
    urls: Vec<String>,
    qr: String,
    code: String,
    locked: bool,
    devices: Vec<Device>,
}

fn urls(s: &Shared) -> (Vec<net::Address>, Vec<String>) {
    let port = *lock(&s.port);
    let addrs = if s.demo {
        vec![net::Address {
            ip: [192, 168, 1, 42].into(),
            interface: "Wi-Fi".into(),
            is_virtual: false,
        }]
    } else {
        net::addresses()
    };
    let urls = if addrs.is_empty() {
        vec![format!("http://localhost:{port}")]
    } else {
        addrs
            .iter()
            .map(|a| format!("http://{}:{port}", a.ip))
            .collect()
    };
    (addrs, urls)
}

#[tauri::command]
fn connection(s: State<'_, Arc<Shared>>) -> Result<Connection, String> {
    let (addresses, urls) = urls(&s);
    let a = lock(&s.auth);
    Ok(Connection {
        port: *lock(&s.port),
        qr: net::qr_svg(&urls[0])?,
        addresses,
        urls,
        code: a.code.clone(),
        locked: a.locked,
        devices: a
            .sessions()
            .iter()
            .map(|x| Device {
                id: x.id.clone(),
                device: x.device.clone(),
                last_seen: x.last_seen,
            })
            .collect(),
    })
}

#[tauri::command]
fn new_code(app: AppHandle, s: State<'_, Arc<Shared>>) {
    if let Some(t) = app.tray_by_id("main") {
        let _ = t.set_tooltip(Some("Deckette"));
    }
    lock(&s.auth).regenerate();
    s.save_auth();
    let _ = s.events.send(Event::Sessions);
}

#[tauri::command]
fn revoke_device(s: State<'_, Arc<Shared>>, id: String) {
    lock(&s.auth).revoke(&id);
    s.save_auth();
    let _ = s.events.send(Event::Sessions);
}

#[tauri::command]
async fn set_port(s: State<'_, Arc<Shared>>, port: u16) -> Result<u16, String> {
    if port < 1024 {
        return Err("le port doit être entre 1024 et 65535".into());
    }
    let actual = server::start(s.inner().clone(), port).await?;
    let mut c = lock(&s.config);
    c.port = port;
    if !s.demo {
        config::save(&s.dir, &c)?;
    }
    Ok(actual)
}

fn save_settings(s: &Shared, f: impl FnOnce(&mut config::Settings)) -> Result<(), String> {
    let mut c = lock(&s.config);
    f(&mut c.settings);
    if s.demo {
        return Ok(());
    }
    config::save(&s.dir, &c)
}

#[tauri::command]
fn set_autostart(s: State<'_, Arc<Shared>>, on: bool) -> Result<(), String> {
    if !s.demo {
        autostart::set(on).map_err(|e| format!("démarrage avec le système : {e}"))?;
    }
    save_settings(&s, |x| x.autostart = on)
}

#[tauri::command]
fn set_auto_update(s: State<'_, Arc<Shared>>, on: bool) -> Result<(), String> {
    save_settings(&s, |x| x.auto_update = on)
}

#[tauri::command]
async fn check_update(app: AppHandle, ui: State<'_, Ui>) -> Result<String, String> {
    if ui.demo {
        return Ok("Mode démo : pas de vérification".into());
    }
    let r = tauri::async_runtime::spawn_blocking(move || check_once(&app, true))
        .await
        .map_err(|e| e.to_string())?;
    if let Err(e) = &r {
        log(&format!("mise à jour : {e}"));
    }
    r.map(|found| match found {
        Some(tag) if cfg!(windows) => format!("Version {tag} installée, redémarrage…"),
        Some(tag) => format!("Nouvelle version {tag} disponible"),
        None => "Deckette est à jour".into(),
    })
}

/// Windows installs and restarts; elsewhere only a notice for the editor.
fn check_once(app: &AppHandle, manual: bool) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        if let updater::Outcome::Installed(tag) = updater::check_and_install(manual)? {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(1));
                app.restart();
            });
            return Ok(Some(tag));
        }
        Ok(None)
    }
    #[cfg(not(windows))]
    {
        let _ = manual;
        let tag = updater::latest_newer()?;
        if let Some(t) = &tag {
            *lock(&app.state::<Ui>().update) = Some(t.clone());
            let _ = app.emit("update-available", t);
        }
        Ok(tag)
    }
}

#[tauri::command]
fn open_release(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(updater::release_url(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_action(s: State<'_, Arc<Shared>>, action: Action) -> Result<(), String> {
    action.validate(|id| lock(&s.config).pages.iter().any(|p| p.id == id))?;
    s.run_action(action).await.map(|_| ())
}

/// Why each kind of action is unavailable here (absent = available).
#[tauri::command]
fn availability(s: State<'_, Arc<Shared>>) -> BTreeMap<String, String> {
    let w = |op, process: &str| Action::Window {
        op,
        process: process.into(),
    };
    let samples = [
        (
            "media",
            Action::Media {
                key: MediaKey::PlayPause,
            },
        ),
        ("keys", Action::Keys { combo: "a".into() }),
        ("text", Action::Text { text: "a".into() }),
        ("dictation", Action::Dictation { enter: false }),
        ("window.minimize", w(WindowOp::Minimize, "")),
        ("window.maximize", w(WindowOp::Maximize, "")),
        ("window.close", w(WindowOp::Close, "")),
        ("window.focus", w(WindowOp::Focus, "x")),
        ("window.showDesktop", w(WindowOp::ShowDesktop, "")),
    ];
    samples
        .into_iter()
        .filter_map(|(k, a)| {
            actions::unavailable(&a, s.os).map(|why| (k.to_string(), why.to_string()))
        })
        .collect()
}

#[tauri::command]
async fn export_config(app: AppHandle, s: State<'_, Arc<Shared>>) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Config Deckette", &["json"])
        .set_file_name("deckette.json")
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let json = serde_json::to_vec_pretty(&*lock(&s.config)).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
async fn import_config(
    app: AppHandle,
    s: State<'_, Arc<Shared>>,
) -> Result<Option<Config>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Config Deckette", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 1 << 20 {
        return Err("fichier trop gros (1 Mo au plus)".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut c = Config::parse(&bytes)?;
    let risky = config::risky_actions(&c);
    if !risky.is_empty() {
        use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogKind};
        let shown: Vec<&str> = risky.iter().take(15).map(String::as_str).collect();
        let more = risky.len().saturating_sub(shown.len());
        let text = format!(
            "Ce fichier contient des actions qui lancent ou ouvrent quelque chose sur ce PC :\n\n{}{}\n\nImporte-le seulement si tu sais d'où il vient.",
            shown.join("\n"),
            if more > 0 {
                format!("\n… et {more} autre(s)")
            } else {
                String::new()
            }
        );
        let ok = app
            .dialog()
            .message(text)
            .title("Importer cette config ?")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Importer".into(),
                "Annuler".into(),
            ))
            .blocking_show();
        if !ok {
            return Ok(None);
        }
    }
    let mut cur = lock(&s.config);
    // Port and settings belong to this PC, not to the imported file.
    c.port = cur.port;
    c.settings = cur.settings.clone();
    if !s.demo {
        config::import(&s.dir, &c)?;
    }
    *cur = c.clone();
    drop(cur);
    let _ = s.events.send(Event::Config);
    Ok(Some(c))
}

/// The editor calls this once its first render is on screen (used by --screenshot).
#[tauri::command]
fn ready(app: AppHandle, ui: State<'_, Ui>) {
    let Some(out) = ui.screenshot.clone() else {
        return;
    };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1200));
        let r = screenshot(&app, &out);
        if let Err(e) = &r {
            eprintln!("--screenshot : {e}");
        }
        app.exit(if r.is_ok() { 0 } else { 1 });
    });
}

#[cfg(windows)]
fn screenshot(app: &AppHandle, out: &std::path::Path) -> Result<(), String> {
    let w = app.get_webview_window("editor").ok_or("fenêtre absente")?;
    let hwnd = w.hwnd().map_err(|e| e.to_string())?;
    let (width, height, rgba) =
        actions::windows::capture(windows::Win32::Foundation::HWND(hwnd.0))?;
    let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&rgba))
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn screenshot(_: &AppHandle, _: &std::path::Path) -> Result<(), String> {
    Err("--screenshot n'existe que sous Windows".into())
}

fn button(id: &str, pos: (u8, u8), label: &str, icon: &str, color: &str, action: Action) -> Button {
    Button {
        id: id.into(),
        row: pos.0,
        col: pos.1,
        label: label.into(),
        icon: icon.into(),
        color: color.into(),
        action,
    }
}

/// --demo: three fictitious pages, never written to disk.
fn demo_config() -> Config {
    let vol = |op, value| Action::Volume { op, value };
    let win = |op| Action::Window {
        op,
        process: String::new(),
    };
    let open = |t: &str| Action::Open { target: t.into() };
    let media = |key| Action::Media { key };
    let page = |p: &str| Action::Page { page: p.into() };
    let grid = |id: &str, name: &str, rows, buttons| Page {
        id: id.into(),
        name: name.into(),
        rows,
        cols: 3,
        buttons,
    };
    Config {
        pages: vec![
            grid(
                "medias",
                "Médias",
                3,
                vec![
                    button(
                        "m1",
                        (0, 0),
                        "Précédent",
                        "SkipBack",
                        "#6366f1",
                        media(MediaKey::Previous),
                    ),
                    button(
                        "m2",
                        (0, 1),
                        "Lecture",
                        "Play",
                        "#22c55e",
                        media(MediaKey::PlayPause),
                    ),
                    button(
                        "m3",
                        (0, 2),
                        "Suivant",
                        "SkipForward",
                        "#6366f1",
                        media(MediaKey::Next),
                    ),
                    button(
                        "m4",
                        (1, 0),
                        "Vol −",
                        "Volume1",
                        "#0ea5e9",
                        vol(VolumeOp::Down, 5),
                    ),
                    button(
                        "m5",
                        (1, 1),
                        "Muet",
                        "VolumeX",
                        "#ef4444",
                        vol(VolumeOp::Mute, 0),
                    ),
                    button(
                        "m6",
                        (1, 2),
                        "Vol +",
                        "Volume2",
                        "#0ea5e9",
                        vol(VolumeOp::Up, 5),
                    ),
                    button(
                        "m7",
                        (2, 0),
                        "Volume 30 %",
                        "Gauge",
                        "#14b8a6",
                        vol(VolumeOp::Set, 30),
                    ),
                    button(
                        "m8",
                        (2, 2),
                        "Applis",
                        "LayoutGrid",
                        "#a855f7",
                        page("applis"),
                    ),
                ],
            ),
            grid(
                "applis",
                "Applis",
                3,
                vec![
                    button(
                        "a1",
                        (0, 0),
                        "Navigateur",
                        "Globe",
                        "#f97316",
                        open("https://example.org"),
                    ),
                    button(
                        "a2",
                        (0, 1),
                        "Musique",
                        "Music",
                        "#22c55e",
                        Action::Launch {
                            path: "spotify.exe".into(),
                            args: vec![],
                        },
                    ),
                    button(
                        "a3",
                        (0, 2),
                        "Discord",
                        "MessageCircle",
                        "#6366f1",
                        Action::Window {
                            op: WindowOp::Focus,
                            process: "discord".into(),
                        },
                    ),
                    button(
                        "a4",
                        (1, 0),
                        "Documents",
                        "Folder",
                        "#eab308",
                        open("C:\\Users\\Public\\Documents"),
                    ),
                    button(
                        "a5",
                        (1, 1),
                        "Terminal",
                        "SquareTerminal",
                        "#64748b",
                        Action::Command {
                            command: "echo bonjour".into(),
                        },
                    ),
                    button(
                        "a6",
                        (1, 2),
                        "Micro coupé",
                        "MicOff",
                        "#ef4444",
                        Action::Keys {
                            combo: "Ctrl+Shift+M".into(),
                        },
                    ),
                    button("a7", (2, 2), "Bureau", "Monitor", "#a855f7", page("bureau")),
                ],
            ),
            grid(
                "bureau",
                "Bureau",
                3,
                vec![
                    button(
                        "b1",
                        (0, 0),
                        "Réduire",
                        "Minimize2",
                        "#0ea5e9",
                        win(WindowOp::Minimize),
                    ),
                    button(
                        "b2",
                        (0, 1),
                        "Agrandir",
                        "Maximize2",
                        "#0ea5e9",
                        win(WindowOp::Maximize),
                    ),
                    button("b3", (0, 2), "Fermer", "X", "#ef4444", win(WindowOp::Close)),
                    button(
                        "b4",
                        (1, 0),
                        "Bureau",
                        "Monitor",
                        "#64748b",
                        win(WindowOp::ShowDesktop),
                    ),
                    button(
                        "b5",
                        (1, 1),
                        "Signature",
                        "PenLine",
                        "#14b8a6",
                        Action::Text {
                            text: "Bonne journée !".into(),
                        },
                    ),
                    button(
                        "b6",
                        (1, 2),
                        "Verrouiller",
                        "Lock",
                        "#f43f5e",
                        Action::Lock {},
                    ),
                    button(
                        "b7",
                        (2, 0),
                        "Dictée",
                        "Mic",
                        "#a855f7",
                        Action::Dictation { enter: false },
                    ),
                ],
            ),
        ],
        ..Config::default()
    }
}

/// Pushes the system volume to phones when it changes (Windows: 300 ms, others: 1 s).
fn watch_volume(s: Arc<Shared>) {
    let every = Duration::from_millis(if cfg!(windows) { 300 } else { 1000 });
    std::thread::spawn(move || {
        let mut last = None;
        loop {
            std::thread::sleep(every);
            // One receiver is our own editor forwarder: poll only while a phone listens.
            if s.events.receiver_count() <= 1 {
                last = None;
                continue;
            }
            if let Ok(v) = actions::get_volume()
                && last != Some(v)
            {
                last = Some(v);
                let _ = s.events.send(Event::Volume(v));
            }
        }
    });
}

fn auto_update(app: AppHandle, s: Arc<Shared>) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        loop {
            if lock(&s.config).settings.auto_update
                && let Err(e) = check_once(&app, false)
            {
                log(&format!("mise à jour : {e}"));
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

/// Global lock: alert in the editor, in the tray tooltip and as a system notification.
fn alert_locked(app: &AppHandle) {
    use tauri_plugin_notification::NotificationExt;
    const MSG: &str = "Trop d'essais de code : nouvelles connexions bloquées. Clique « Nouveau code » dans Deckette.";
    log(MSG);
    let _ = app.emit("sessions-changed", ());
    if let Some(t) = app.tray_by_id("main") {
        let _ = t.set_tooltip(Some("Deckette : connexions bloquées"));
    }
    if let Err(e) = app
        .notification()
        .builder()
        .title("Deckette")
        .body(MSG)
        .show()
    {
        log(&format!("notification : {e}"));
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Ouvrir l'éditeur", true, None::<&str>)?;
    let copy = MenuItem::with_id(app, "copy", "Copier l'adresse", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &copy, &quit])?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("Deckette")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show_editor(app),
            "copy" => {
                use tauri_plugin_clipboard_manager::ClipboardExt;
                let url = urls(&app.state::<Arc<Shared>>()).1.remove(0);
                if let Err(e) = app.clipboard().write_text(url) {
                    log(&format!("presse-papiers : {e}"));
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                show_editor(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let arg_after = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let screenshot = arg_after("--screenshot").map(PathBuf::from);
    let demo = screenshot.is_some() || args.iter().any(|a| a == "--demo");
    let minimized = args.iter().any(|a| a == "--minimized");
    DEMO.store(demo, Ordering::Relaxed);
    let ui = Ui {
        demo,
        view: arg_after("--view").unwrap_or_else(|| "pupitre".into()),
        screenshot,
        update: Default::default(),
    };

    let dir = config::dir();
    let first_launch = !dir.join("config.json").exists();
    let (config, auth) = if demo {
        let mut a = auth::Auth::fresh();
        a.code = "12345".into();
        (demo_config(), a)
    } else {
        let c = config::load(&dir).unwrap_or_else(|e| {
            log(&format!(
                "config.json invalide, mis de côté en config.json.invalide : {e}"
            ));
            let _ = std::fs::rename(dir.join("config.json"), dir.join("config.json.invalide"));
            Config::default()
        });
        (c, auth::Auth::load(&dir))
    };
    let shared = Shared::new(demo, dir, config, auth);

    let mut builder = tauri::Builder::default();
    if !demo {
        // A demo or screenshot run must not take the real instance's place.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_editor(app)
        }));
    }
    let r = builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(shared.clone())
        .manage(ui)
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_config,
            save_pages,
            connection,
            new_code,
            revoke_device,
            set_port,
            set_autostart,
            set_auto_update,
            check_update,
            open_release,
            test_action,
            availability,
            export_config,
            import_config,
            ready,
        ])
        .setup(move |app| {
            let s = shared.clone();
            if !demo {
                #[cfg(windows)]
                updater::cleanup();
                if first_launch {
                    s.save_auth();
                    if let Err(e) = config::save(&s.dir, &lock(&s.config)) {
                        log(&format!("config.json : {e}"));
                    }
                }
                // A debug build would register the dev exe at login: release only.
                if !cfg!(debug_assertions)
                    && let Err(e) = autostart::set(lock(&s.config).settings.autostart)
                {
                    log(&format!("démarrage avec le système : {e}"));
                }
                watch_volume(s.clone());
                auto_update(app.handle().clone(), s.clone());
            }
            let preferred = *lock(&s.port);
            if let Err(e) = tauri::async_runtime::block_on(server::start(s.clone(), preferred)) {
                log(&e);
            }
            let handle = app.handle().clone();
            let mut rx = s.events.subscribe();
            tauri::async_runtime::spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                loop {
                    match rx.recv().await {
                        Ok(Event::Sessions) => {
                            let _ = handle.emit("sessions-changed", ());
                        }
                        Ok(Event::Locked) => alert_locked(&handle),
                        Ok(_) | Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => break,
                    }
                }
            });
            setup_tray(app)?;
            if lock(&s.auth).locked {
                alert_locked(app.handle());
            }
            if !minimized && let Some(w) = app.get_webview_window("editor") {
                let _ = w.show();
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            // Closing hides: the server keeps answering the phones.
            if let WindowEvent::CloseRequested { api, .. } = e
                && w.app_handle().state::<Ui>().screenshot.is_none()
            {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .run(tauri::generate_context!());
    if let Err(e) = r {
        log(&format!("démarrage : {e}"));
    }
}
