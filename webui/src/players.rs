use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::{Extension, Json};
use chrono::Utc;
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{format_time, freshness};
use crate::auth::{admin_cookie_header, CurrentUser};
use crate::AppState;

const LINK_CODE_CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const LINK_CODE_SECONDS: i64 = 10 * 60;
const LINK_CODE_RETENTION_SECONDS: i64 = 24 * 60 * 60;
const MAX_STATUS_CHARS: usize = 60;

#[derive(Serialize)]
pub struct PlayerRow {
    pub uuid: String,
    pub name: String,
    pub email: Option<String>,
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
    email: String,
    linked_uuid: Option<String>,
    linked_name: Option<String>,
    my_status: String,
    is_admin: bool,
    admin_unlocked: bool,
    code: Option<String>,
    error_text: Option<String>,
    message_text: Option<String>,
    stale: bool,
    last_round_text: String,
}

pub async fn players_page(
    State(state): State<AppState>,
    Extension(user): Extension<CurrentUser>,
    headers: HeaderMap,
    Query(query): Query<PlayersQuery>,
) -> Response {
    let conn = state.db.lock().unwrap();
    let players = match load_players(&conn) {
        Ok(players) => players,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let linked = players
        .iter()
        .find(|player| player.email.as_deref() == Some(user.email.as_str()))
        .map(|player| {
            (
                player.uuid.clone(),
                player.name.clone(),
                player.status.clone(),
            )
        });
    let (stale, last_round_text) = freshness(&conn);
    let template = PlayersTemplate {
        players,
        email: user.email.clone(),
        linked_uuid: linked.as_ref().map(|(uuid, _, _)| uuid.clone()),
        linked_name: linked.as_ref().map(|(_, name, _)| name.clone()),
        my_status: linked
            .as_ref()
            .map(|(_, _, status)| status.clone())
            .unwrap_or_default(),
        is_admin: user.is_admin(&state.auth),
        admin_unlocked: state.auth.admin_unlocked(&user.email, &headers),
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
    let conn = state.db.lock().unwrap();
    match load_players(&conn) {
        Ok(players) => Json(players).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn start_link(
    State(state): State<AppState>,
    Extension(user): Extension<CurrentUser>,
    headers: HeaderMap,
    _body: Bytes,
) -> Response {
    let now = Utc::now().timestamp();
    let expiry = now + LINK_CODE_SECONDS;
    let mut conn = state.db.lock().unwrap();
    let tx = match conn.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if tx
        .execute(
            "DELETE FROM link_codes WHERE expires_at <= ?1",
            params![now - LINK_CODE_RETENTION_SECONDS],
        )
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let mut code = new_code();
    loop {
        let exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM link_codes WHERE code = ?1",
                params![code],
                |row| row.get(0),
            )
            .optional()
            .unwrap_or(None);
        if exists.is_none() {
            break;
        }
        code = new_code();
    }
    if tx
        .execute("DELETE FROM link_codes WHERE email = ?1", params![user.email])
        .is_err()
        || tx
            .execute(
                "INSERT INTO link_codes (code, email, expires_at) VALUES (?1, ?2, ?3)",
                params![code, user.email, expiry],
            )
            .is_err()
        || tx.commit().is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if wants_form(&headers) {
        redirect(&format!("/players?code={code}&message=code_created"))
    } else {
        Json(json!({ "code": code, "expires_at": expiry })).into_response()
    }
}

pub async fn update_my_status(
    State(state): State<AppState>,
    Extension(user): Extension<CurrentUser>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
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
    let conn = state.db.lock().unwrap();
    let changed = conn
        .execute(
            "UPDATE players SET status = ?1 WHERE email = ?2",
            params![status, user.email],
        )
        .unwrap_or(0);
    if changed == 0 {
        return if wants_form(&headers) {
            redirect("/players?error=not_linked")
        } else {
            (
                StatusCode::FORBIDDEN,
                Json(json!({ "ok": false, "reason": "account is not linked" })),
            )
                .into_response()
        };
    }
    if wants_form(&headers) {
        redirect("/players?message=status_saved")
    } else {
        Json(json!({ "ok": true, "status": status })).into_response()
    }
}

pub async fn admin_unlock(
    State(state): State<AppState>,
    Extension(user): Extension<CurrentUser>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !user.is_admin(&state.auth) {
        return if wants_form(&headers) {
            redirect("/players?error=not_admin")
        } else {
            StatusCode::FORBIDDEN.into_response()
        };
    }
    let fields = parse_body(&headers, &body).unwrap_or_default();
    let password = fields.get("password").map(String::as_str).unwrap_or("");
    if !state.auth.password_matches(password) {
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
    let token = state.auth.create_admin_session(&user.email);
    let response = if wants_form(&headers) {
        redirect("/players?message=admin_unlocked")
    } else {
        Json(json!({ "ok": true })).into_response()
    };
    with_admin_cookie(response, &token)
}

pub async fn admin_unlink(
    State(state): State<AppState>,
    Extension(user): Extension<CurrentUser>,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    _body: Bytes,
) -> Response {
    if !user.is_admin(&state.auth) || !state.auth.admin_unlocked(&user.email, &headers) {
        return if wants_form(&headers) {
            redirect("/players?error=admin_locked")
        } else {
            StatusCode::FORBIDDEN.into_response()
        };
    }
    let conn = state.db.lock().unwrap();
    let changed = conn
        .execute(
            "UPDATE players SET email = NULL, linked_at = NULL WHERE uuid = ?1",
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

fn load_players(conn: &Connection) -> rusqlite::Result<Vec<PlayerRow>> {
    let mut stmt = conn.prepare(
        "SELECT uuid, name, email, linked_at, status, online, last_seen FROM players \
         WHERE email IS NOT NULL AND email <> '' \
         ORDER BY online DESC, name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |row| {
        let name: String = row.get(1)?;
        let linked_at: Option<i64> = row.get(3)?;
        let last_seen: Option<i64> = row.get(6)?;
        let initial = name
            .chars()
            .next()
            .map(|value| value.to_uppercase().to_string())
            .unwrap_or_default();
        Ok(PlayerRow {
            uuid: row.get(0)?,
            name,
            email: row.get(2)?,
            linked_at: linked_at.map(format_time),
            status: row.get(4)?,
            online: row.get::<_, i64>(5)? != 0,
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

fn redirect(location: &str) -> Response {
    match HeaderValue::from_str(location) {
        Ok(value) => (StatusCode::SEE_OTHER, [(header::LOCATION, value)]).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn with_admin_cookie(mut response: Response, token: &str) -> Response {
    if let Ok(value) = HeaderValue::from_str(&admin_cookie_header(token)) {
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
        "not_admin" => "Only the admin can do that.",
        "wrong_password" => "Wrong admin password.",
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
