use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{format_time, freshness};
use crate::auth::{
    cookie_header, cookie_value, new_session_token, same_origin, ADMIN_COOKIE, ADMIN_SESSION_SECONDS,
    SESSION_COOKIE, SESSION_COOKIE_SECONDS,
};
use crate::AppState;

const LINK_CODE_CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const LINK_CODE_SECONDS: i64 = 10 * 60;
const LINK_CODE_RETENTION_SECONDS: i64 = 24 * 60 * 60;
const MAX_LINK_CODES: i64 = 500;
const MAX_STATUS_CHARS: usize = 60;

#[derive(Serialize)]
pub struct PlayerRow {
    pub uuid: String,
    pub name: String,
    pub linked_at: Option<String>,
    pub status: String,
    pub online: bool,
    pub last_seen: Option<String>,
    #[serde(skip)]
    pub initial: String,
    #[serde(skip)]
    pub last_seen_text: String,
}

#[derive(Deserialize)]
pub struct PlayersQuery {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Template)]
#[template(path = "players.html")]
struct PlayersTemplate {
    players: Vec<PlayerRow>,
    linked_uuid: Option<String>,
    linked_name: Option<String>,
    my_status: String,
    admin_unlocked: bool,
    code: Option<String>,
    error_text: Option<String>,
    message_text: Option<String>,
    stale: bool,
    last_round_text: String,
}

pub async fn players_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PlayersQuery>,
) -> Response {
    let now = Utc::now().timestamp();
    let conn = state.db.lock().unwrap();
    let players = match load_players(&conn, now) {
        Ok(players) => players,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let linked: Option<(String, String, String)> = cookie_value(&headers, SESSION_COOKIE)
        .and_then(|token| {
            conn.query_row(
                "SELECT p.uuid, p.name, p.status FROM players p \
                 JOIN browser_sessions s ON s.token = p.browser_token \
                 WHERE p.browser_token = ?1 AND s.expires_at > ?2",
                params![token, now],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .ok()
            .flatten()
        });
    let (stale, last_round_text) = freshness(&conn);
    let template = PlayersTemplate {
        players,
        linked_uuid: linked.as_ref().map(|(uuid, _, _)| uuid.clone()),
        linked_name: linked.as_ref().map(|(_, name, _)| name.clone()),
        my_status: linked
            .as_ref()
            .map(|(_, _, status)| status.clone())
            .unwrap_or_default(),
        admin_unlocked: state.auth.admin_unlocked(&headers),
        code: query.code,
        error_text: query.error.map(error_text).filter(|value| !value.is_empty()),
        message_text: query
            .message
            .map(message_text)
            .filter(|value| !value.is_empty()),
        stale,
        last_round_text,
    };
    render(template)
}

pub async fn players_json(State(state): State<AppState>) -> Response {
    let now = Utc::now().timestamp();
    let conn = state.db.lock().unwrap();
    match load_players(&conn, now) {
        Ok(players) => Json(players).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn start_link(
    State(state): State<AppState>,
    headers: HeaderMap,
    _body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    if !state.limits.link_start_allowed() {
        return rate_limited(&headers);
    }
    let now = Utc::now().timestamp();
    let mut conn = state.db.lock().unwrap();
    let tx = match conn.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let issued = match start_link_tx(&tx, &headers, now) {
        Ok(Some(issued)) => issued,
        Ok(None) => return rate_limited(&headers),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if tx.commit().is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    state.limits.record_link_start();
    let (code, browser_token) = issued;
    let response = if wants_form(&headers) {
        redirect(&format!("/players?code={code}&message=code_created"))
    } else {
        Json(json!({ "code": code, "expires_at": now + LINK_CODE_SECONDS })).into_response()
    };
    with_cookie(response, SESSION_COOKIE, &browser_token, SESSION_COOKIE_SECONDS)
}

fn start_link_tx(
    tx: &Transaction,
    headers: &HeaderMap,
    now: i64,
) -> rusqlite::Result<Option<(String, String)>> {
    tx.execute(
        "DELETE FROM link_codes WHERE expires_at <= ?1",
        params![now - LINK_CODE_RETENTION_SECONDS],
    )?;
    tx.execute("DELETE FROM browser_sessions WHERE expires_at <= ?1", params![now])?;
    tx.execute(
        "UPDATE players SET browser_token = NULL, linked_at = NULL \
         WHERE browser_token IS NOT NULL \
         AND browser_token NOT IN (SELECT token FROM browser_sessions)",
        [],
    )?;
    let mut browser_token = None;
    if let Some(candidate) = cookie_value(headers, SESSION_COOKIE).filter(|token| valid_session_token(token)) {
        let expires: Option<i64> = tx
            .query_row(
                "SELECT expires_at FROM browser_sessions WHERE token = ?1",
                params![candidate],
                |row| row.get(0),
            )
            .optional()?;
        if expires.map(|value| value > now).unwrap_or(false) {
            tx.execute(
                "UPDATE browser_sessions SET expires_at = ?1 WHERE token = ?2",
                params![now + SESSION_COOKIE_SECONDS as i64, candidate],
            )?;
            browser_token = Some(candidate);
        }
    }
    let browser_token = match browser_token {
        Some(token) => token,
        None => {
            let token = new_session_token();
            tx.execute(
                "INSERT INTO browser_sessions (token, expires_at) VALUES (?1, ?2)",
                params![token, now + SESSION_COOKIE_SECONDS as i64],
            )?;
            token
        }
    };
    let outstanding: i64 = tx.query_row(
        "SELECT COUNT(*) FROM link_codes WHERE browser_token <> ?1",
        params![browser_token],
        |row| row.get(0),
    )?;
    if outstanding >= MAX_LINK_CODES {
        return Ok(None);
    }
    let mut code = new_code();
    loop {
        let exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM link_codes WHERE code = ?1",
                params![code],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            break;
        }
        code = new_code();
    }
    tx.execute(
        "DELETE FROM link_codes WHERE browser_token = ?1",
        params![browser_token],
    )?;
    tx.execute(
        "INSERT INTO link_codes (code, browser_token, expires_at) VALUES (?1, ?2, ?3)",
        params![code, browser_token, now + LINK_CODE_SECONDS],
    )?;
    Ok(Some((code, browser_token)))
}

pub async fn update_my_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    let fields = match parse_body(&headers, &body) {
        Ok(fields) => fields,
        Err(()) => return status_error(&headers, "bad_request", "bad request"),
    };
    let status = match fields.get("status") {
        Some(value) => value.trim().to_string(),
        None => return status_error(&headers, "missing_status", "status field is required"),
    };
    if status.chars().count() > MAX_STATUS_CHARS {
        return status_error(
            &headers,
            "status_too_long",
            "status line must be 60 characters or less",
        );
    }
    let browser_token = match cookie_value(&headers, SESSION_COOKIE) {
        Some(token) => token,
        None => return not_linked(&headers),
    };
    let now = Utc::now().timestamp();
    let conn = state.db.lock().unwrap();
    let changed = conn
        .execute(
            "UPDATE players SET status = ?1 WHERE browser_token = ?2 \
             AND EXISTS (SELECT 1 FROM browser_sessions WHERE token = ?2 AND expires_at > ?3)",
            params![status, browser_token, now],
        )
        .unwrap_or(0);
    if changed == 0 {
        return not_linked(&headers);
    }
    if wants_form(&headers) {
        redirect("/players?message=status_saved")
    } else {
        Json(json!({ "ok": true, "status": status })).into_response()
    }
}

pub async fn admin_unlock(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    if !state.limits.admin_allowed() {
        return rate_limited(&headers);
    }
    let fields = parse_body(&headers, &body).unwrap_or_default();
    let password = fields.get("password").map(String::as_str).unwrap_or("");
    if !state.auth.password_matches(password) {
        state.limits.record_admin_failure();
        return if wants_form(&headers) {
            redirect("/players?error=wrong_password")
        } else {
            (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "ok": false, "reason": "wrong admin password" })),
            )
                .into_response()
        };
    }
    state.limits.clear_admin_failures();
    let token = state.auth.create_admin_session();
    let response = if wants_form(&headers) {
        redirect("/players?message=admin_unlocked")
    } else {
        Json(json!({ "ok": true })).into_response()
    };
    with_cookie(response, ADMIN_COOKIE, &token, ADMIN_SESSION_SECONDS)
}

pub async fn admin_unlink(
    State(state): State<AppState>,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    _body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    if !state.auth.admin_unlocked(&headers) {
        return if wants_form(&headers) {
            redirect("/players?error=admin_locked")
        } else {
            StatusCode::FORBIDDEN.into_response()
        };
    }
    let conn = state.db.lock().unwrap();
    let changed = conn
        .execute(
            "UPDATE players SET browser_token = NULL, linked_at = NULL WHERE uuid = ?1",
            params![uuid],
        )
        .unwrap_or(0);
    if changed == 0 {
        return if wants_form(&headers) {
            redirect("/players?error=missing_player")
        } else {
            StatusCode::NOT_FOUND.into_response()
        };
    }
    if wants_form(&headers) {
        redirect("/players?message=unlinked")
    } else {
        Json(json!({ "ok": true })).into_response()
    }
}

fn load_players(conn: &Connection, now: i64) -> rusqlite::Result<Vec<PlayerRow>> {
    let mut stmt = conn.prepare(
        "SELECT p.uuid, p.name, p.linked_at, p.status, p.online, p.last_seen \
         FROM players p \
         JOIN browser_sessions s ON s.token = p.browser_token \
         WHERE p.browser_token IS NOT NULL AND p.browser_token <> '' AND s.expires_at > ?1 \
         ORDER BY p.online DESC, p.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map(params![now], |row| {
        let name: String = row.get(1)?;
        let linked_at: Option<i64> = row.get(2)?;
        let last_seen: Option<i64> = row.get(5)?;
        let initial = name
            .chars()
            .next()
            .map(|value| value.to_uppercase().to_string())
            .unwrap_or_default();
        Ok(PlayerRow {
            uuid: row.get(0)?,
            name,
            linked_at: linked_at.map(format_time),
            status: row.get(3)?,
            online: row.get::<_, i64>(4)? != 0,
            last_seen: last_seen.map(format_time),
            initial,
            last_seen_text: last_seen.map(format_time).unwrap_or_else(|| "never".to_string()),
        })
    })?;
    let mut players = Vec::new();
    for row in rows {
        players.push(row?);
    }
    Ok(players)
}

fn new_code() -> String {
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| LINK_CODE_CHARS[rng.gen_range(0..LINK_CODE_CHARS.len())] as char)
        .collect()
}

fn valid_session_token(token: &str) -> bool {
    token.len() == 32 && token.chars().all(|value| value.is_ascii_alphanumeric())
}

fn parse_body(headers: &HeaderMap, body: &Bytes) -> Result<HashMap<String, String>, ()> {
    if wants_form(headers) {
        return serde_urlencoded::from_bytes(body).map_err(|_| ());
    }
    if body.is_empty() {
        return Ok(HashMap::new());
    }
    let map: HashMap<String, serde_json::Value> = serde_json::from_slice(body).map_err(|_| ())?;
    Ok(map
        .into_iter()
        .filter_map(|(key, value)| value.as_str().map(|text| (key, text.to_string())))
        .collect())
}

fn wants_form(headers: &HeaderMap) -> bool {
    let form_content = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.starts_with("application/x-www-form-urlencoded"))
        .unwrap_or(false);
    let accepts_html = headers
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.contains("text/html"))
        .unwrap_or(false);
    form_content || accepts_html
}

fn status_error(headers: &HeaderMap, code: &str, reason: &str) -> Response {
    if wants_form(headers) {
        redirect(&format!("/players?error={code}"))
    } else {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "reason": reason })),
        )
            .into_response()
    }
}

fn not_linked(headers: &HeaderMap) -> Response {
    if wants_form(headers) {
        redirect("/players?error=not_linked")
    } else {
        (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "reason": "account is not linked" })),
        )
            .into_response()
    }
}

fn rate_limited(headers: &HeaderMap) -> Response {
    if wants_form(headers) {
        redirect("/players?error=rate_limited")
    } else {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "ok": false, "reason": "too many requests" })),
        )
            .into_response()
    }
}

fn cross_origin() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({ "ok": false, "reason": "cross-origin request rejected" })),
    )
        .into_response()
}

fn redirect(location: &str) -> Response {
    match HeaderValue::from_str(location) {
        Ok(value) => (StatusCode::SEE_OTHER, [(header::LOCATION, value)]).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn with_cookie(mut response: Response, name: &str, token: &str, max_age_seconds: u64) -> Response {
    if let Ok(value) = HeaderValue::from_str(&cookie_header(name, token, max_age_seconds)) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

fn render<T: Template>(template: T) -> Response {
    match template.render() {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn error_text(code: String) -> String {
    match code.as_str() {
        "status_too_long" => "Status line must be 60 characters or fewer.",
        "missing_status" => "Status field is required.",
        "bad_request" => "Bad request.",
        "not_linked" => "Link your account first.",
        "wrong_password" => "Wrong admin password.",
        "rate_limited" => "Too many requests. Try again in a minute.",
        "admin_locked" => "Unlock admin actions first.",
        "missing_player" => "Player not found.",
        _ => "",
    }
    .to_string()
}

fn message_text(code: String) -> String {
    match code.as_str() {
        "status_saved" => "Status line saved.",
        "admin_unlocked" => "Admin actions unlocked for 12 hours.",
        "unlinked" => "Link removed.",
        "code_created" => "Type /stock link <code> in game within 10 minutes.",
        _ => "",
    }
    .to_string()
}
