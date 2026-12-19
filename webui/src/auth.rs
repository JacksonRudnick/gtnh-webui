use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::{header, HeaderMap};
use rand::distributions::{Alphanumeric, DistString};
use sha2::{Digest, Sha256};

pub const ADMIN_SESSION_SECONDS: u64 = 12 * 3600;
pub const ADMIN_COOKIE: &str = "__Host-admin_session";
pub const SESSION_COOKIE: &str = "__Host-stock_session";
pub const SESSION_COOKIE_SECONDS: u64 = 30 * 24 * 3600;

#[derive(Clone)]
struct AdminSession {
    expires_at: Instant,
}

#[derive(Clone)]
pub struct AuthConfig {
    admin_password_digest: [u8; 32],
    admin_sessions: Arc<Mutex<HashMap<String, AdminSession>>>,
}

impl AuthConfig {
    pub fn from_env() -> Result<Self, String> {
        let admin_password = required_env_exact("ADMIN_PASSWORD")?;
        Ok(Self {
            admin_password_digest: password_digest(&admin_password),
            admin_sessions: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn for_tests(admin_password: &str) -> Self {
        Self {
            admin_password_digest: password_digest(admin_password),
            admin_sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn password_matches(&self, candidate: &str) -> bool {
        let candidate_digest = password_digest(candidate);
        constant_time_eq(&candidate_digest, &self.admin_password_digest)
    }

    pub fn create_admin_session(&self) -> String {
        let token = new_session_token();
        let now = Instant::now();
        let mut sessions = self.admin_sessions.lock().unwrap();
        sessions.retain(|_, session| session.expires_at > now);
        sessions.insert(
            token.clone(),
            AdminSession {
                expires_at: now + Duration::from_secs(ADMIN_SESSION_SECONDS),
            },
        );
        token
    }

    pub fn admin_unlocked(&self, headers: &HeaderMap) -> bool {
        let token = match cookie_value(headers, ADMIN_COOKIE) {
            Some(value) => value,
            None => return false,
        };
        let now = Instant::now();
        let sessions = self.admin_sessions.lock().unwrap();
        match sessions.get(&token) {
            Some(session) => session.expires_at > now,
            None => false,
        }
    }
}

pub fn new_session_token() -> String {
    Alphanumeric.sample_string(&mut rand::thread_rng(), 32)
}

pub fn cookie_header(name: &str, token: &str, max_age_seconds: u64) -> String {
    format!("{name}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_seconds}; Secure")
}

pub fn same_origin(headers: &HeaderMap) -> bool {
    if let Some(site) = headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
    {
        return site.trim().eq_ignore_ascii_case("same-origin");
    }
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .map(str::trim);
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(str::trim);
    match (origin, host) {
        (Some(origin), Some(host)) => {
            let origin_host = origin
                .split_once("://")
                .map(|(_, rest)| rest)
                .unwrap_or(origin);
            let origin_host = origin_host.split('/').next().unwrap_or(origin_host);
            origin_host.eq_ignore_ascii_case(host)
        }
        _ => false,
    }
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let header = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in header.split(';') {
        let mut pieces = part.trim().splitn(2, '=');
        if pieces.next().map(|value| value.trim()) == Some(name) {
            return pieces.next().map(|value| value.trim().to_string());
        }
    }
    None
}

fn password_digest(password: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    hasher.finalize().into()
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn required_env_exact(name: &str) -> Result<String, String> {
    let value = std::env::var(name).unwrap_or_default();
    if value.trim().is_empty() {
        Err(format!("{name} is required and must not be blank"))
    } else {
        Ok(value)
    }
}
