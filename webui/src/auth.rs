use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use rand::distributions::{Alphanumeric, DistString};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::AppState;

const JWKS_MAX_AGE: Duration = Duration::from_secs(3600);
const ADMIN_SESSION_SECONDS: u64 = 12 * 3600;
pub const ADMIN_COOKIE: &str = "admin_session";

#[derive(Clone)]
enum KeySource {
    Remote {
        url: String,
        cache: Arc<Mutex<Option<CachedKeys>>>,
    },
    Static {
        keys: Arc<HashMap<String, DecodingKey>>,
    },
}

#[derive(Clone)]
struct CachedKeys {
    fetched_at: Instant,
    keys: HashMap<String, DecodingKey>,
}

#[derive(Clone)]
struct AdminSession {
    email: String,
    expires_at: Instant,
}

#[derive(Clone)]
pub struct AuthConfig {
    pub aud: String,
    pub issuer: String,
    pub admin_email: String,
    admin_password_digest: [u8; 32],
    source: KeySource,
    admin_sessions: Arc<Mutex<HashMap<String, AdminSession>>>,
}

#[derive(Debug, Deserialize)]
struct AccessClaims {
    #[serde(default)]
    email: String,
}

#[derive(Clone, Debug)]
pub struct CurrentUser {
    pub email: String,
}

impl CurrentUser {
    pub fn is_admin(&self, auth: &AuthConfig) -> bool {
        auth.is_admin_email(&self.email)
    }
}

impl AuthConfig {
    pub fn from_env() -> Result<Self, String> {
        let team_domain = required_env("ACCESS_TEAM_DOMAIN")?;
        let aud = required_env("ACCESS_AUD")?;
        let admin_email = required_env("ADMIN_EMAIL")?.to_lowercase();
        let admin_password = required_env_exact("ADMIN_PASSWORD")?;
        let admin_password_digest = password_digest(&admin_password);
        let domain = team_domain
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_string();
        let issuer = format!("https://{domain}");
        let url = format!("https://{domain}/cdn-cgi/access/certs");
        Ok(Self {
            aud,
            issuer,
            admin_email,
            admin_password_digest,
            source: KeySource::Remote {
                url,
                cache: Arc::new(Mutex::new(None)),
            },
            admin_sessions: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn for_tests(
        aud: &str,
        issuer: &str,
        kid: &str,
        public_pem: &[u8],
        admin_email: &str,
        admin_password: &str,
    ) -> Self {
        let key = DecodingKey::from_rsa_pem(public_pem).expect("test public key");
        let mut keys = HashMap::new();
        keys.insert(kid.to_string(), key);
        Self {
            aud: aud.to_string(),
            issuer: issuer.to_string(),
            admin_email: admin_email.to_lowercase(),
            admin_password_digest: password_digest(admin_password),
            source: KeySource::Static {
                keys: Arc::new(keys),
            },
            admin_sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn verify_token(&self, client: &reqwest::Client, token: &str) -> Result<String, String> {
        let header = decode_header(token).map_err(|_| "bad token header".to_string())?;
        if header.alg != Algorithm::RS256 {
            return Err("bad token algorithm".to_string());
        }
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&self.aud]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_required_spec_claims(&["exp", "aud", "iss"]);

        let kid = header.kid.unwrap_or_default();
        let keys = self.keys(client, &kid).await?;
        let mut last_error = "unknown signing key".to_string();
        for (key_id, key) in keys {
            if !kid.is_empty() && key_id != kid {
                continue;
            }
            match decode::<AccessClaims>(token, &key, &validation) {
                Ok(data) => {
                    let email = data.claims.email.trim().to_lowercase();
                    if email.is_empty() {
                        return Err("token has no email".to_string());
                    }
                    return Ok(email);
                }
                Err(err) => last_error = err.to_string(),
            }
        }
        Err(last_error)
    }

    async fn keys(
        &self,
        client: &reqwest::Client,
        kid: &str,
    ) -> Result<HashMap<String, DecodingKey>, String> {
        match &self.source {
            KeySource::Static { keys } => Ok((**keys).clone()),
            KeySource::Remote { url, cache } => {
                let cached = {
                    let guard = cache.lock().unwrap();
                    guard.clone().filter(|entry| entry.fetched_at.elapsed() < JWKS_MAX_AGE)
                };
                if let Some(entry) = cached {
                    if kid.is_empty() || entry.keys.contains_key(kid) {
                        return Ok(entry.keys);
                    }
                }
                let response = client
                    .get(url)
                    .send()
                    .await
                    .map_err(|err| format!("could not fetch Access certs: {err}"))?;
                if !response.status().is_success() {
                    return Err(format!("Access certs returned {}", response.status()));
                }
                let set: JwkSet = response
                    .json()
                    .await
                    .map_err(|err| format!("bad Access certs: {err}"))?;
                let mut keys = HashMap::new();
                for jwk in &set.keys {
                    let key_id = match &jwk.common.key_id {
                        Some(value) => value.clone(),
                        None => continue,
                    };
                    if let Ok(key) = DecodingKey::from_jwk(jwk) {
                        keys.insert(key_id, key);
                    }
                }
                if keys.is_empty() {
                    return Err("Access certs had no usable keys".to_string());
                }
                {
                    let mut guard = cache.lock().unwrap();
                    *guard = Some(CachedKeys {
                        fetched_at: Instant::now(),
                        keys: keys.clone(),
                    });
                }
                Ok(keys)
            }
        }
    }

    pub fn is_admin_email(&self, email: &str) -> bool {
        email.trim().eq_ignore_ascii_case(&self.admin_email)
    }

    pub fn password_matches(&self, candidate: &str) -> bool {
        let candidate_digest = password_digest(candidate);
        constant_time_eq(&candidate_digest, &self.admin_password_digest)
    }

    pub fn create_admin_session(&self, email: &str) -> String {
        let token = Alphanumeric.sample_string(&mut rand::thread_rng(), 32);
        let now = Instant::now();
        let mut sessions = self.admin_sessions.lock().unwrap();
        sessions.retain(|_, session| session.expires_at > now);
        sessions.insert(
            token.clone(),
            AdminSession {
                email: email.trim().to_lowercase(),
                expires_at: now + Duration::from_secs(ADMIN_SESSION_SECONDS),
            },
        );
        token
    }

    pub fn admin_unlocked(&self, email: &str, headers: &HeaderMap) -> bool {
        if !self.is_admin_email(email) {
            return false;
        }
        let token = match cookie_value(headers, ADMIN_COOKIE) {
            Some(value) => value,
            None => return false,
        };
        let now = Instant::now();
        let sessions = self.admin_sessions.lock().unwrap();
        match sessions.get(&token) {
            Some(session) => {
                session.expires_at > now && session.email.eq_ignore_ascii_case(email.trim())
            }
            None => false,
        }
    }
}

pub fn admin_cookie_header(token: &str) -> String {
    format!("{ADMIN_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={ADMIN_SESSION_SECONDS}; Secure")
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

pub async fn require_access(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let token = match request
        .headers()
        .get("cf-access-jwt-assertion")
        .and_then(|value| value.to_str().ok())
    {
        Some(value) if !value.trim().is_empty() => value.trim().to_string(),
        _ => return StatusCode::UNAUTHORIZED.into_response(),
    };
    match state.auth.verify_token(&state.http, &token).await {
        Ok(email) => {
            request.extensions_mut().insert(CurrentUser { email });
            next.run(request).await
        }
        Err(_) => StatusCode::UNAUTHORIZED.into_response(),
    }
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

fn required_env(name: &str) -> Result<String, String> {
    let value = std::env::var(name).unwrap_or_default();
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        Err(format!("{name} is required and must not be blank"))
    } else {
        Ok(trimmed)
    }
}

fn required_env_exact(name: &str) -> Result<String, String> {
    let value = std::env::var(name).unwrap_or_default();
    if value.trim().is_empty() {
        Err(format!("{name} is required and must not be blank"))
    } else {
        Ok(value)
    }
}
