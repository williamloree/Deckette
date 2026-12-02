//! LAN server (axum): the phone page, /api/login, /api/state, /api/press/{id}, /api/volume, /ws.
//! The phone only ever sends a button id; the action comes from our own config.

use crate::actions::{self, Action, Os, VolumeState};
use crate::auth::{Auth, LoginError, SESSION_DAYS};
use crate::config::Config;
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::{broadcast, oneshot};

pub const COOKIE: &str = "deckette_session";
pub const PORT_TRIES: u16 = 11;

#[derive(RustEmbed)]
#[folder = "../dist"]
struct Assets;

#[derive(Clone, Debug)]
pub enum Event {
    Volume(VolumeState),
    /// Pages or buttons changed: phones reload the grid.
    Config,
    /// Sessions or code changed: phones re-check their session, the editor refreshes.
    Sessions,
    /// The server is restarting on another port.
    Closing,
    /// Too many failed codes: global lock set, code regenerated.
    Locked,
}

pub struct Shared {
    pub demo: bool,
    pub dir: PathBuf,
    pub os: Os,
    pub config: Mutex<Config>,
    pub auth: Mutex<Auth>,
    pub events: broadcast::Sender<Event>,
    pub port: Mutex<u16>,
    shutdown: Mutex<Option<oneshot::Sender<()>>>,
    pub demo_volume: Mutex<VolumeState>,
}

/// A poisoned lock only means another thread panicked mid-update: keep serving.
pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    pub fn new(demo: bool, dir: PathBuf, config: Config, auth: Auth) -> Arc<Shared> {
        Arc::new(Shared {
            demo,
            dir,
            os: Os::current(),
            port: Mutex::new(config.port),
            config: Mutex::new(config),
            auth: Mutex::new(auth),
            events: broadcast::channel(64).0,
            shutdown: Mutex::new(None),
            demo_volume: Mutex::new(VolumeState {
                level: 40,
                muted: false,
            }),
        })
    }

    pub fn save_auth(&self) {
        if !self.demo
            && let Err(e) = lock(&self.auth).save(&self.dir)
        {
            crate::log(&format!("secret.json : {e}"));
        }
    }

    pub fn volume(&self) -> Result<VolumeState, String> {
        if self.demo {
            return Ok(*lock(&self.demo_volume));
        }
        actions::get_volume()
    }

    pub async fn set_volume(&self, level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
        let level = level.map(|l| l.min(100));
        if self.demo {
            let mut v = lock(&self.demo_volume);
            v.level = level.unwrap_or(v.level);
            v.muted = muted.unwrap_or(v.muted);
            let _ = self.events.send(Event::Volume(*v));
            return Ok(());
        }
        tokio::task::spawn_blocking(move || actions::set_volume(level, muted))
            .await
            .map_err(|e| e.to_string())?
    }

    /// Runs a button's action. Returns the page to show for "page" actions.
    pub async fn run_action(&self, action: Action) -> Result<Option<String>, String> {
        if let Action::Page { page } = &action {
            return Ok(Some(page.clone()));
        }
        let plan = actions::plan(&action, self.os)?;
        if self.demo {
            if let actions::Plan::Volume(op, v) = plan {
                let cur = *lock(&self.demo_volume);
                let (level, muted) = match op {
                    actions::VolumeOp::Mute => (None, Some(!cur.muted)),
                    _ => (Some(actions::new_level(op, v, cur.level)), None),
                };
                self.set_volume(level, muted).await?;
            }
            return Ok(None);
        }
        tokio::task::spawn_blocking(move || actions::execute(plan))
            .await
            .map_err(|e| e.to_string())??;
        Ok(None)
    }
}

/// Binds the first free port from `preferred`, serves until `stop` or a restart. Returns the port.
pub async fn start(s: Arc<Shared>, preferred: u16) -> Result<u16, String> {
    stop(&s);
    let mut last = String::new();
    for port in preferred..preferred.saturating_add(PORT_TRIES) {
        match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            Ok(listener) => {
                let (tx, rx) = oneshot::channel();
                *lock(&s.shutdown) = Some(tx);
                *lock(&s.port) = port;
                let app = router(s.clone()).into_make_service_with_connect_info::<SocketAddr>();
                tokio::spawn(async move {
                    let r = axum::serve(listener, app)
                        .with_graceful_shutdown(async {
                            let _ = rx.await;
                        })
                        .await;
                    if let Err(e) = r {
                        crate::log(&format!("serveur : {e}"));
                    }
                });
                return Ok(port);
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!(
        "aucun port libre entre {preferred} et {} ({last})",
        preferred.saturating_add(PORT_TRIES - 1)
    ))
}

pub fn stop(s: &Shared) {
    if let Some(tx) = lock(&s.shutdown).take() {
        let _ = s.events.send(Event::Closing);
        let _ = tx.send(());
    }
}

pub fn router(s: Arc<Shared>) -> Router {
    Router::new()
        .route("/", get(|| asset("remote.html".into())))
        .route("/remote.html", get(|| asset("remote.html".into())))
        .route(
            "/manifest.webmanifest",
            get(|| asset("manifest.webmanifest".into())),
        )
        .route("/icon.svg", get(|| asset("icon.svg".into())))
        .route("/icon-192.png", get(|| asset("icon-192.png".into())))
        .route("/icon-512.png", get(|| asset("icon-512.png".into())))
        .route(
            "/assets/{file}",
            get(|Path(f): Path<String>| asset(format!("assets/{f}"))),
        )
        .route("/api/login", post(login))
        .route("/api/state", get(state))
        .route("/api/press/{id}", post(press))
        // The only route taking free text (dictation): larger body, everything else 4 KB.
        .route(
            "/api/dictate/{id}",
            post(dictate).layer(DefaultBodyLimit::max(16 * 1024)),
        )
        .route("/api/volume", post(volume))
        .route("/ws", get(ws))
        .layer(DefaultBodyLimit::max(4096))
        .layer(axum::middleware::from_fn(security_headers))
        .with_state(s)
}

async fn security_headers(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let mut r = next.run(req).await;
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ws: wss:; manifest-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    r
}

async fn asset(path: String) -> Response {
    let Some(f) = Assets::get(&path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let ext = path.rsplit('.').next().unwrap_or("");
    let mime = match ext {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webmanifest" => "application/manifest+json",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    (
        [(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, cache)],
        Body::from(f.data.into_owned()),
    )
        .into_response()
}

fn err(code: StatusCode, msg: &str) -> Response {
    (code, Json(json!({ "error": msg }))).into_response()
}

fn cookie<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// Blocks DNS rebinding: the phone always types an IP address.
fn host_ok(h: &HeaderMap) -> bool {
    let Some(host) = h.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let name = match host.rsplit_once(':') {
        Some((n, p)) if p.bytes().all(|b| b.is_ascii_digit()) => n,
        _ => host,
    };
    name == "localhost"
        || name
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok()
}

/// State-changing requests and the WebSocket must come from our own page.
fn origin_ok(h: &HeaderMap) -> bool {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin = h.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    match (host, origin) {
        (Some(host), Some(o)) => o.strip_prefix("http://").is_some_and(|rest| rest == host),
        _ => false,
    }
}

fn authed(s: &Shared, h: &HeaderMap) -> bool {
    s.demo || cookie(h, COOKIE).is_some_and(|t| lock(&s.auth).check(t))
}

/// None = allowed; Some(response) = refused.
fn guard(s: &Shared, h: &HeaderMap, mutating: bool) -> Option<Response> {
    if !host_ok(h) {
        return Some(err(StatusCode::FORBIDDEN, "adresse non autorisée"));
    }
    if mutating && !origin_ok(h) {
        return Some(err(StatusCode::FORBIDDEN, "origine refusée"));
    }
    if !authed(s, h) {
        return Some(err(StatusCode::UNAUTHORIZED, "code d'accès requis"));
    }
    None
}

#[derive(Deserialize)]
struct LoginBody {
    code: String,
}

async fn login(
    State(s): State<Arc<Shared>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(b): Json<LoginBody>,
) -> Response {
    if !host_ok(&h) || !origin_ok(&h) {
        return err(StatusCode::FORBIDDEN, "origine refusée");
    }
    if s.demo {
        return Json(json!({ "ok": true })).into_response();
    }
    let code: String = b
        .code
        .chars()
        .filter(|c| !c.is_whitespace())
        .take(16)
        .collect();
    let ua = h
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let r = lock(&s.auth).login(addr.ip(), &code, ua, Instant::now());
    match r {
        Ok(token) => {
            s.save_auth();
            let _ = s.events.send(Event::Sessions);
            let c = format!(
                "{COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
                SESSION_DAYS * 86_400
            );
            ([(header::SET_COOKIE, c)], Json(json!({ "ok": true }))).into_response()
        }
        Err(LoginError::Wrong) => err(StatusCode::UNAUTHORIZED, "Code incorrect"),
        Err(LoginError::LockedNow) => {
            // New code and lock must survive a restart.
            s.save_auth();
            let _ = s.events.send(Event::Locked);
            err(StatusCode::UNAUTHORIZED, "Code incorrect")
        }
        Err(LoginError::Locked) => err(
            StatusCode::LOCKED,
            "Connexions bloquées après trop d'essais : demande un nouveau code sur le PC",
        ),
        Err(LoginError::Blocked(secs)) => err(
            StatusCode::TOO_MANY_REQUESTS,
            &format!("Trop d'essais. Réessaie dans {secs} s"),
        ),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhoneButton {
    id: String,
    row: u8,
    col: u8,
    label: String,
    icon: String,
    color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    dictation: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhonePage {
    id: String,
    name: String,
    rows: u8,
    cols: u8,
    buttons: Vec<PhoneButton>,
}

/// What the phone sees: no action details (commands, paths) ever leave the PC.
fn phone_pages(c: &Config) -> Vec<PhonePage> {
    c.pages
        .iter()
        .map(|p| PhonePage {
            id: p.id.clone(),
            name: p.name.clone(),
            rows: p.rows,
            cols: p.cols,
            buttons: p
                .buttons
                .iter()
                .map(|b| PhoneButton {
                    id: b.id.clone(),
                    row: b.row,
                    col: b.col,
                    label: b.label.clone(),
                    icon: b.icon.clone(),
                    color: b.color.clone(),
                    page: match &b.action {
                        Action::Page { page } => Some(page.clone()),
                        _ => None,
                    },
                    dictation: matches!(b.action, Action::Dictation { .. }),
                })
                .collect(),
        })
        .collect()
}

async fn state(State(s): State<Arc<Shared>>, h: HeaderMap) -> Response {
    if let Some(r) = guard(&s, &h, false) {
        return r;
    }
    let pages = phone_pages(&lock(&s.config));
    let s2 = s.clone();
    let volume = tokio::task::spawn_blocking(move || s2.volume().ok())
        .await
        .ok()
        .flatten();
    Json(json!({ "pages": pages, "volume": volume })).into_response()
}

async fn press(State(s): State<Arc<Shared>>, h: HeaderMap, Path(id): Path<String>) -> Response {
    if let Some(r) = guard(&s, &h, true) {
        return r;
    }
    let action = lock(&s.config)
        .pages
        .iter()
        .flat_map(|p| &p.buttons)
        .find(|b| b.id == id)
        .map(|b| b.action.clone());
    let Some(action) = action else {
        return err(StatusCode::NOT_FOUND, "bouton introuvable");
    };
    match s.run_action(action).await {
        Ok(page) => Json(json!({ "ok": true, "page": page })).into_response(),
        Err(e) => (StatusCode::OK, Json(json!({ "ok": false, "error": e }))).into_response(),
    }
}

#[derive(Deserialize)]
struct DictateBody {
    text: String,
}

/// Types dictated text for a dictation button. The text is never logged nor interpreted.
async fn dictate(
    State(s): State<Arc<Shared>>,
    h: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    if let Some(r) = guard(&s, &h, true) {
        return r;
    }
    let Ok(b) = serde_json::from_slice::<DictateBody>(&body) else {
        return err(StatusCode::BAD_REQUEST, "requête invalide");
    };
    let action = lock(&s.config)
        .pages
        .iter()
        .flat_map(|p| &p.buttons)
        .find(|b| b.id == id)
        .map(|b| b.action.clone());
    let Some(action) = action else {
        return err(StatusCode::NOT_FOUND, "bouton introuvable");
    };
    let plan = match actions::plan_dictation(&action, &b.text, s.os) {
        Ok(p) => p,
        Err(e) if !matches!(action, Action::Dictation { .. }) => {
            return err(StatusCode::BAD_REQUEST, &e);
        }
        Err(e) if b.text.chars().count() > actions::DICTATION_MAX => {
            return err(StatusCode::BAD_REQUEST, &e);
        }
        Err(e) => return Json(json!({ "ok": false, "error": e })).into_response(),
    };
    if s.demo {
        return Json(json!({ "ok": true })).into_response();
    }
    let r = tokio::task::spawn_blocking(move || actions::execute(plan))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
    match r {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => Json(json!({ "ok": false, "error": e })).into_response(),
    }
}

#[derive(Deserialize)]
struct VolumeBody {
    level: Option<u8>,
    muted: Option<bool>,
}

async fn volume(State(s): State<Arc<Shared>>, h: HeaderMap, Json(b): Json<VolumeBody>) -> Response {
    if let Some(r) = guard(&s, &h, true) {
        return r;
    }
    if b.level.is_some_and(|l| l > 100) {
        return err(StatusCode::BAD_REQUEST, "volume : 0 à 100");
    }
    match s.set_volume(b.level, b.muted).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => (StatusCode::OK, Json(json!({ "ok": false, "error": e }))).into_response(),
    }
}

async fn ws(
    State(s): State<Arc<Shared>>,
    h: HeaderMap,
    up: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    if let Some(r) = guard(&s, &h, true) {
        return r;
    }
    let up = match up {
        Ok(u) => u,
        Err(e) => return e.into_response(),
    };
    let token = cookie(&h, COOKIE).unwrap_or("").to_string();
    up.max_message_size(1024)
        .on_upgrade(move |sock| ws_loop(s, sock, token))
}

fn volume_msg(v: VolumeState) -> Message {
    Message::Text(
        json!({ "type": "volume", "level": v.level, "muted": v.muted })
            .to_string()
            .into(),
    )
}

async fn ws_loop(s: Arc<Shared>, mut sock: WebSocket, token: String) {
    let mut rx = s.events.subscribe();
    let s2 = s.clone();
    if let Ok(Some(v)) = tokio::task::spawn_blocking(move || s2.volume().ok()).await {
        let _ = sock.send(volume_msg(v)).await;
    }
    loop {
        tokio::select! {
            ev = rx.recv() => {
                let msg = match ev {
                    Ok(Event::Volume(v)) => volume_msg(v),
                    Ok(Event::Config) => Message::Text(r#"{"type":"config"}"#.into()),
                    Ok(Event::Sessions) => {
                        if s.demo || lock(&s.auth).check(&token) { continue; }
                        let _ = sock.send(Message::Text(r#"{"type":"logout"}"#.into())).await;
                        break;
                    }
                    Ok(Event::Closing) | Err(broadcast::error::RecvError::Closed) => break,
                    Ok(Event::Locked) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
                };
                if sock.send(msg).await.is_err() { break; }
            }
            m = sock.recv() => match m {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            }
        }
    }
    let _ = sock.send(Message::Close(None)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::sample;
    use axum::http::Request;
    use tower::ServiceExt;

    fn shared() -> Arc<Shared> {
        let dir = std::env::temp_dir().join(format!("deckette-srv-{}", crate::config::random_id()));
        Shared::new(false, dir, sample(), Auth::fresh())
    }

    fn req(method: &str, uri: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
        let mut r = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "192.168.1.2:4650")
            .header(header::ORIGIN, "http://192.168.1.2:4650")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(c) = cookie {
            r = r.header(header::COOKIE, format!("{COOKIE}={c}"));
        }
        let mut r = r.body(Body::from(body.to_string())).unwrap();
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 168, 1, 50], 5000))));
        r
    }

    async fn call(s: &Arc<Shared>, r: Request<Body>) -> (StatusCode, HeaderMap, serde_json::Value) {
        let res = router(s.clone()).oneshot(r).await.unwrap();
        let (st, h) = (res.status(), res.headers().clone());
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        (st, h, serde_json::from_slice(&b).unwrap_or_default())
    }

    fn ws_req(cookie: Option<&str>) -> Request<Body> {
        let mut r = req("GET", "/ws", "", cookie);
        let h = r.headers_mut();
        h.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        h.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
        h.insert(
            header::SEC_WEBSOCKET_VERSION,
            HeaderValue::from_static("13"),
        );
        h.insert(
            header::SEC_WEBSOCKET_KEY,
            HeaderValue::from_static("dGhlIHNhbXBsZSBub25jZQ=="),
        );
        r
    }

    /// Real WebSocket handshake over TCP; returns the status line.
    async fn raw_ws(port: u16, cookie: Option<&str>) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut t = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        let c = cookie
            .map(|c| format!("Cookie: {COOKIE}={c}\r\n"))
            .unwrap_or_default();
        let r = format!(
            "GET /ws HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n{c}\r\n"
        );
        t.write_all(r.as_bytes()).await.unwrap();
        let mut buf = [0u8; 256];
        let n = t.read(&mut buf).await.unwrap();
        String::from_utf8_lossy(&buf[..n])
            .lines()
            .next()
            .unwrap_or("")
            .to_string()
    }

    #[tokio::test]
    async fn everything_needs_a_session() {
        let s = shared();
        for r in [
            req("GET", "/api/state", "", None),
            req("POST", "/api/press/b1", "", None),
            req("POST", "/api/volume", r#"{"level":10}"#, None),
            req("POST", "/api/dictate/d1", r#"{"text":"salut"}"#, None),
            ws_req(None),
            req("GET", "/api/state", "", Some(&"a".repeat(64))),
            ws_req(Some(&"a".repeat(64))),
        ] {
            assert_eq!(call(&s, r).await.0, StatusCode::UNAUTHORIZED);
        }
    }

    #[tokio::test]
    async fn login_then_use_then_new_code() {
        let s = shared();
        let (st, _, _) = call(&s, req("POST", "/api/login", r#"{"code":"abcde"}"#, None)).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
        let code = lock(&s.auth).code.clone();
        let (st, h, _) = call(
            &s,
            req(
                "POST",
                "/api/login",
                &format!(r#"{{"code":"{code}"}}"#),
                None,
            ),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let set = h.get(header::SET_COOKIE).unwrap().to_str().unwrap();
        assert!(set.contains("HttpOnly") && set.contains("SameSite=Strict"));
        let token = set
            .split(';')
            .next()
            .unwrap()
            .split_once('=')
            .unwrap()
            .1
            .to_string();

        let (st, _, body) = call(&s, req("GET", "/api/state", "", Some(&token))).await;
        assert_eq!(st, StatusCode::OK);
        // The phone never sees the action itself.
        assert!(!body.to_string().contains("playPause"));
        assert_eq!(body["pages"][0]["buttons"][0]["id"], "b1");
        assert_eq!(
            call(&s, req("POST", "/api/press/nope", "", Some(&token)))
                .await
                .0,
            StatusCode::NOT_FOUND
        );
        let port = start(s.clone(), 47700).await.unwrap();
        assert!(raw_ws(port, Some(&token)).await.contains(" 101 "));
        assert!(raw_ws(port, None).await.contains(" 401 "));

        lock(&s.auth).regenerate();
        assert_eq!(
            call(&s, req("GET", "/api/state", "", Some(&token))).await.0,
            StatusCode::UNAUTHORIZED
        );
        assert!(raw_ws(port, Some(&token)).await.contains(" 401 "));
        stop(&s);
    }

    #[tokio::test]
    async fn sixth_try_is_refused_with_delay() {
        let s = shared();
        let code = lock(&s.auth).code.clone();
        let bad = format!("{:05}", (code.parse::<u32>().unwrap() + 1) % 100_000);
        for _ in 0..5 {
            let r = call(
                &s,
                req(
                    "POST",
                    "/api/login",
                    &format!(r#"{{"code":"{bad}"}}"#),
                    None,
                ),
            )
            .await;
            assert_eq!(r.0, StatusCode::UNAUTHORIZED);
        }
        let (st, _, body) = call(
            &s,
            req(
                "POST",
                "/api/login",
                &format!(r#"{{"code":"{code}"}}"#),
                None,
            ),
        )
        .await;
        assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["error"], "Trop d'essais. Réessaie dans 60 s");
    }

    #[tokio::test]
    async fn dictation_route() {
        let s = Shared::new(true, std::env::temp_dir(), sample(), Auth::fresh());
        lock(&s.config).pages[0].buttons[1].action = Action::Dictation { enter: true };
        let ok = call(
            &s,
            req(
                "POST",
                "/api/dictate/b2",
                r#"{"text":"Bonne journée !"}"#,
                None,
            ),
        )
        .await;
        assert_eq!((ok.0, ok.2["ok"].clone()), (StatusCode::OK, json!(true)));
        // Not a dictation button, unknown button, too long, malformed.
        assert_eq!(
            call(&s, req("POST", "/api/dictate/b1", r#"{"text":"x"}"#, None))
                .await
                .0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            call(&s, req("POST", "/api/dictate/zz", r#"{"text":"x"}"#, None))
                .await
                .0,
            StatusCode::NOT_FOUND
        );
        let long = format!(r#"{{"text":"{}"}}"#, "a".repeat(2001));
        assert_eq!(
            call(&s, req("POST", "/api/dictate/b2", &long, None))
                .await
                .0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            call(&s, req("POST", "/api/dictate/b2", "{}", None)).await.0,
            StatusCode::BAD_REQUEST
        );
        // 2000 accented characters fit in the 16 KB body; 4 KB stays the limit elsewhere.
        let max = format!(r#"{{"text":"{}"}}"#, "é".repeat(2000));
        assert_eq!(
            call(&s, req("POST", "/api/dictate/b2", &max, None)).await.0,
            StatusCode::OK
        );
        let big = format!(r#"{{"level":1,"x":"{}"}}"#, "a".repeat(5000));
        assert_eq!(
            call(&s, req("POST", "/api/volume", &big, None)).await.0,
            StatusCode::PAYLOAD_TOO_LARGE
        );
        // The phone learns which buttons are dictations, nothing more.
        let st = call(&s, req("GET", "/api/state", "", None)).await.2;
        assert_eq!(st["pages"][0]["buttons"][1]["dictation"], json!(true));
        assert!(st["pages"][0]["buttons"][0].get("dictation").is_none());
    }

    #[tokio::test]
    async fn global_lock_is_saved_and_refuses_logins() {
        let s = shared();
        let mut ev = s.events.subscribe();
        let old = lock(&s.auth).code.clone();
        let bad = format!("{:05}", (old.parse::<u32>().unwrap() + 1) % 100_000);
        for i in 0..50u8 {
            let mut r = req(
                "POST",
                "/api/login",
                &format!(r#"{{"code":"{bad}"}}"#),
                None,
            );
            r.extensions_mut()
                .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, i / 2], 5000))));
            call(&s, r).await;
        }
        assert!(matches!(ev.try_recv(), Ok(Event::Locked)));
        let saved = Auth::load(&s.dir);
        assert!(saved.locked);
        let new = lock(&s.auth).code.clone();
        assert_ne!(new, old);
        assert_eq!(saved.code, new);
        let (st, _, _) = call(
            &s,
            req(
                "POST",
                "/api/login",
                &format!(r#"{{"code":"{new}"}}"#),
                None,
            ),
        )
        .await;
        assert_eq!(st, StatusCode::LOCKED);
    }

    #[tokio::test]
    async fn foreign_origin_and_host_are_refused() {
        let s = shared();
        let code = lock(&s.auth).code.clone();
        let mut r = req(
            "POST",
            "/api/login",
            &format!(r#"{{"code":"{code}"}}"#),
            None,
        );
        r.headers_mut().insert(
            header::ORIGIN,
            HeaderValue::from_static("http://evil.example"),
        );
        assert_eq!(call(&s, r).await.0, StatusCode::FORBIDDEN);
        let mut r = req("GET", "/api/state", "", None);
        r.headers_mut()
            .insert(header::HOST, HeaderValue::from_static("evil.example:4650"));
        assert_eq!(call(&s, r).await.0, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn port_fallback() {
        let s = shared();
        let first = start(s.clone(), 47650).await.unwrap();
        let s2 = shared();
        let second = start(s2.clone(), first).await.unwrap();
        assert_ne!(first, second);
        assert!(second > first && second < first + PORT_TRIES);
        stop(&s);
        stop(&s2);
    }
}
