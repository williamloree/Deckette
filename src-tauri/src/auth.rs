//! 5-digit access code, sessions (stored hashed), attempt limits per IP and overall.

use crate::config::{hex, write_atomic};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::path::Path;
use std::time::{Duration, Instant};

pub const SESSION_DAYS: u64 = 30;
const FAILS_PER_SERIES: u32 = 5;
const FIRST_BLOCK: Duration = Duration::from_secs(60);
const MAX_BLOCK: Duration = Duration::from_secs(3600);
const GLOBAL_MAX: usize = 50;
const HOUR: Duration = Duration::from_secs(3600);
const MAX_SESSIONS: usize = 100;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    hash: String,
    pub device: String,
    pub created: u64,
    pub last_seen: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    code: String,
    sessions: Vec<Session>,
    #[serde(default)]
    locked: bool,
}

#[derive(Default, Clone, Copy)]
struct IpState {
    fails: u32,
    series: u32,
    blocked_until: Option<Instant>,
}

#[derive(Debug, PartialEq)]
pub enum LoginError {
    Wrong,
    /// Seconds left.
    Blocked(u64),
    /// Global lock: only "Nouveau code" on the PC lifts it.
    Locked,
    /// This failure tripped the global lock (code regenerated): save and alert.
    LockedNow,
}

pub struct Auth {
    pub code: String,
    sessions: Vec<Session>,
    ips: HashMap<IpAddr, IpState>,
    global_fails: VecDeque<Instant>,
    /// Too many failures overall: the code was regenerated and new logins are refused until
    /// the PC owner clicks "Nouveau code". Persisted, so a restart does not lift it.
    pub locked: bool,
}

fn new_code() -> String {
    format!("{:05}", rand::random_range(0..100_000u32))
}

fn sha(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "iPhone · Safari", "Android · Chrome"…
pub fn device_name(ua: &str) -> String {
    let os = [
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Mac OS", "Mac"),
        ("Linux", "Linux"),
    ]
    .iter()
    .find(|(k, _)| ua.contains(k))
    .map_or("Appareil", |(_, v)| v);
    let browser = [
        ("EdgA/", "Edge"),
        ("Edg/", "Edge"),
        ("SamsungBrowser", "Samsung Internet"),
        ("Firefox/", "Firefox"),
        ("FxiOS", "Firefox"),
        ("CriOS", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ]
    .iter()
    .find(|(k, _)| ua.contains(k))
    .map_or("navigateur", |(_, v)| v);
    format!("{os} · {browser}")
}

impl Auth {
    pub fn fresh() -> Auth {
        Auth {
            code: new_code(),
            sessions: vec![],
            ips: HashMap::new(),
            global_fails: VecDeque::new(),
            locked: false,
        }
    }

    /// Loads secret.json, or creates a code on first launch.
    pub fn load(dir: &Path) -> Auth {
        let mut a = Auth::fresh();
        if let Some(s) = std::fs::read(dir.join("secret.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Stored>(&b).ok())
            .filter(|s| s.code.len() == 5 && s.code.bytes().all(|c| c.is_ascii_digit()))
        {
            a.code = s.code;
            a.locked = s.locked;
            let now = unix_now();
            a.sessions = s
                .sessions
                .into_iter()
                .filter(|x| now.saturating_sub(x.last_seen) < SESSION_DAYS * 86_400)
                .collect();
        }
        a
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let s = Stored {
            code: self.code.clone(),
            sessions: self.sessions.clone(),
            locked: self.locked,
        };
        write_atomic(
            &dir.join("secret.json"),
            &serde_json::to_vec(&s).map_err(|e| e.to_string())?,
        )
    }

    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }

    /// Returns the session token (to put in the cookie) or why it was refused.
    pub fn login(
        &mut self,
        ip: IpAddr,
        code: &str,
        ua: &str,
        now: Instant,
    ) -> Result<String, LoginError> {
        let left = |until: Instant| {
            until
                .saturating_duration_since(now)
                .as_millis()
                .div_ceil(1000)
                .max(1) as u64
        };
        let st = self.ips.get(&ip).copied().unwrap_or_default();
        if let Some(u) = st.blocked_until.filter(|u| *u > now) {
            return Err(LoginError::Blocked(left(u)));
        }
        if self.locked {
            return Err(LoginError::Locked);
        }
        if ct_eq(code.as_bytes(), self.code.as_bytes()) {
            self.ips.remove(&ip);
            let mut raw = [0u8; 32];
            rand::fill(&mut raw);
            let token = hex(&raw);
            let t = unix_now();
            self.sessions.push(Session {
                id: crate::config::random_id(),
                hash: sha(&token),
                device: device_name(ua),
                created: t,
                last_seen: t,
            });
            if self.sessions.len() > MAX_SESSIONS {
                self.sessions
                    .sort_by_key(|s| std::cmp::Reverse(s.last_seen));
                self.sessions.truncate(MAX_SESSIONS);
            }
            return Ok(token);
        }
        let mut st = st;
        st.fails += 1;
        if st.fails >= FAILS_PER_SERIES {
            let block = FIRST_BLOCK
                .saturating_mul(1 << st.series.min(16))
                .min(MAX_BLOCK);
            st.blocked_until = Some(now + block);
            st.series += 1;
            st.fails = 0;
        }
        if self.ips.len() > 10_000 {
            self.ips
                .retain(|_, s| s.blocked_until.is_some_and(|u| u > now));
        }
        self.ips.insert(ip, st);
        while self
            .global_fails
            .front()
            .is_some_and(|t| now.duration_since(*t) > HOUR)
        {
            self.global_fails.pop_front();
        }
        self.global_fails.push_back(now);
        if self.global_fails.len() >= GLOBAL_MAX {
            // Every guess so far is wasted on the old code; the PC owner reads the new one.
            self.code = new_code();
            self.locked = true;
            self.global_fails.clear();
            return Err(LoginError::LockedNow);
        }
        Err(LoginError::Wrong)
    }

    /// Valid session for this cookie token? Refreshes its last activity.
    pub fn check(&mut self, token: &str) -> bool {
        if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
        let h = sha(token);
        let now = unix_now();
        self.sessions
            .retain(|s| now.saturating_sub(s.last_seen) < SESSION_DAYS * 86_400);
        match self
            .sessions
            .iter_mut()
            .find(|s| ct_eq(s.hash.as_bytes(), h.as_bytes()))
        {
            Some(s) => {
                s.last_seen = now;
                true
            }
            None => false,
        }
    }

    /// "Nouveau code": every phone is logged out, the global lock is lifted.
    pub fn regenerate(&mut self) {
        self.code = new_code();
        self.sessions.clear();
        self.global_fails.clear();
        self.locked = false;
    }

    pub fn revoke(&mut self, id: &str) {
        self.sessions.retain(|s| s.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(n: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, n])
    }

    fn wrong(a: &Auth) -> String {
        format!("{:05}", (a.code.parse::<u32>().unwrap() + 1) % 100_000)
    }

    #[test]
    fn code_shape() {
        for _ in 0..50 {
            let a = Auth::fresh();
            assert_eq!(a.code.len(), 5);
            assert!(a.code.bytes().all(|b| b.is_ascii_digit()));
        }
    }

    #[test]
    fn five_errors_block_one_minute_then_double() {
        let mut a = Auth::fresh();
        let t0 = Instant::now();
        let bad = wrong(&a);
        for _ in 0..5 {
            assert_eq!(a.login(ip(2), &bad, "", t0), Err(LoginError::Wrong));
        }
        // 6th attempt, even with the right code: refused, 60 s.
        let good = a.code.clone();
        assert_eq!(a.login(ip(2), &good, "", t0), Err(LoginError::Blocked(60)));
        // Another IP is not blocked.
        assert!(a.login(ip(3), &bad, "", t0).is_err());
        assert!(a.login(ip(4), &good, "", t0).is_ok());
        // Next series: 2 min, then 4 min…, capped at 1 h.
        let t1 = t0 + Duration::from_secs(61);
        for _ in 0..5 {
            assert_eq!(a.login(ip(2), &bad, "", t1), Err(LoginError::Wrong));
        }
        assert_eq!(a.login(ip(2), &good, "", t1), Err(LoginError::Blocked(120)));
        let mut t = t1;
        for _ in 0..10 {
            t += Duration::from_secs(3601);
            for _ in 0..5 {
                let _ = a.login(ip(2), &bad, "", t);
            }
        }
        assert_eq!(a.login(ip(2), &good, "", t), Err(LoginError::Blocked(3600)));
        // Once the block is over, the right code works and resets the IP.
        assert!(
            a.login(ip(2), &good, "", t + Duration::from_secs(3601))
                .is_ok()
        );
    }

    #[test]
    fn global_limit_regenerates_code() {
        let mut a = Auth::fresh();
        let t0 = Instant::now();
        let old = a.code.clone();
        let bad = wrong(&a);
        for i in 0..50u8 {
            // 2 tries per IP to stay under the per-IP limit.
            let _ = a.login(ip(i / 2), &bad, "", t0);
        }
        assert_ne!(a.code, old);
        assert!(a.locked);
        let new = a.code.clone();
        assert_eq!(a.login(ip(200), &new, "", t0), Err(LoginError::Locked));
        // Still locked two hours later: no automatic lift.
        let later = t0 + Duration::from_secs(7200);
        assert_eq!(a.login(ip(201), &new, "", later), Err(LoginError::Locked));
        // The PC owner clicks "Nouveau code": lock lifted.
        a.regenerate();
        let c = a.code.clone();
        assert!(a.login(ip(200), &c, "", t0).is_ok());
    }

    #[test]
    fn lock_keeps_sessions_and_survives_restart() {
        let dir =
            std::env::temp_dir().join(format!("deckette-auth-{}", crate::config::random_id()));
        let mut a = Auth::fresh();
        let t0 = Instant::now();
        let code = a.code.clone();
        let tok = a.login(ip(1), &code, "", t0).unwrap();
        let bad = wrong(&a);
        let mut last = Err(LoginError::Wrong);
        for i in 0..50u8 {
            last = a.login(ip(10 + i / 2), &bad, "", t0);
        }
        assert_eq!(last, Err(LoginError::LockedNow));
        // Phones already connected keep working.
        assert!(a.check(&tok));
        a.save(&dir).unwrap();
        let mut b = Auth::load(&dir);
        assert!(b.locked);
        assert_eq!(b.code, a.code);
        assert!(b.check(&tok));
        let new = b.code.clone();
        assert_eq!(b.login(ip(99), &new, "", t0), Err(LoginError::Locked));
    }

    #[test]
    fn sessions_and_new_code() {
        let mut a = Auth::fresh();
        let c = a.code.clone();
        let tok = a
            .login(
                ip(5),
                &c,
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0) Safari/604.1",
                Instant::now(),
            )
            .unwrap();
        assert_eq!(tok.len(), 64);
        assert!(a.check(&tok));
        assert!(!a.check(&"0".repeat(64)));
        assert!(!a.check("not-a-token"));
        assert_eq!(a.sessions()[0].device, "iPhone · Safari");
        // Stored hashed, never in clear.
        assert!(!serde_json::to_string(&a.sessions).unwrap().contains(&tok));
        let id = a.sessions()[0].id.clone();
        a.revoke(&id);
        assert!(!a.check(&tok));
        let c = a.code.clone();
        let tok = a.login(ip(5), &c, "", Instant::now()).unwrap();
        a.regenerate();
        assert!(!a.check(&tok));
        assert_ne!(a.code, c);
    }

    #[test]
    fn devices() {
        assert_eq!(
            device_name(
                "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 Chrome/131.0 Mobile Safari/537.36"
            ),
            "Android · Chrome"
        );
        assert_eq!(device_name(""), "Appareil · navigateur");
    }
}
