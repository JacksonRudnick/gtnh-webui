use std::collections::BTreeMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db;
use crate::AppState;

#[derive(Serialize)]
pub struct ItemRow {
    pub key: String,
    pub name: String,
    pub total: i64,
    pub stored: i64,
    pub carried: i64,
    #[serde(skip)]
    pub initial: String,
}

#[derive(Clone, Serialize)]
pub struct NavFace {
    pub uuid: String,
    pub name: String,
    pub initial: String,
}

#[derive(Serialize)]
pub struct ContainerRow {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub dimension: Option<i64>,
    pub x: Option<i64>,
    pub y: Option<i64>,
    pub z: Option<i64>,
    pub count: i64,
    #[serde(skip)]
    pub last_seen: String,
    #[serde(skip)]
    pub place: String,
}

#[derive(Serialize)]
pub struct UnsupportedRow {
    pub id: String,
    #[serde(rename = "class")]
    pub class_name: String,
    pub dimension: Option<i64>,
    pub x: Option<i64>,
    pub y: Option<i64>,
    pub z: Option<i64>,
    #[serde(skip)]
    pub place: String,
    #[serde(skip)]
    pub last_seen: String,
}

#[derive(Serialize)]
pub struct UsageRow {
    pub hour: String,
    #[serde(skip)]
    pub hour_key: i64,
    pub used: i64,
    pub gained: i64,
    pub was_in_stock: bool,
    pub in_stock: String,
}

#[derive(Serialize)]
pub struct ItemDetail {
    pub key: String,
    pub name: String,
    pub total: i64,
    pub stored: i64,
    pub carried: i64,
    pub containers: Vec<ContainerRow>,
    pub usage: Vec<UsageRow>,
    #[serde(skip)]
    pub initial: String,
}

#[derive(Deserialize)]
pub struct ItemsQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub sort: String,
}

#[derive(Template)]
#[template(path = "items.html")]
struct ItemsTemplate {
    q: String,
    sort: String,
    items: Vec<ItemRow>,
    team_faces: Vec<NavFace>,
    online_count: usize,
    stale: bool,
    last_round_text: String,
}

#[derive(Template)]
#[template(path = "storage.html")]
struct StorageTemplate {
    containers: Vec<ContainerRow>,
    unsupported: Vec<UnsupportedRow>,
    team_faces: Vec<NavFace>,
    online_count: usize,
    stale: bool,
    last_round_text: String,
}

#[derive(Template)]
#[template(path = "item_detail.html")]
struct ItemDetailTemplate {
    key: String,
    name: String,
    initial: String,
    total: i64,
    stored: i64,
    carried: i64,
    containers: Vec<ContainerRow>,
    usage: Vec<UsageRow>,
    team_faces: Vec<NavFace>,
    online_count: usize,
    stale: bool,
    last_round_text: String,
}

pub async fn items_json(
    State(state): State<AppState>,
    Query(query): Query<ItemsQuery>,
) -> Response {
    let conn = state.db.lock().unwrap();
    match load_items(&conn, &query.q, &query.sort) {
        Ok(items) => Json(items).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn item_json(State(state): State<AppState>, Path(key): Path<String>) -> Response {
    let conn = state.db.lock().unwrap();
    match load_detail(&conn, &key) {
        Ok(Some(detail)) => Json(detail).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn items_page(State(state): State<AppState>, Query(query): Query<ItemsQuery>) -> Response {
    let conn = state.db.lock().unwrap();
    let items = match load_items(&conn, &query.q, &query.sort) {
        Ok(items) => items,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let now = Utc::now().timestamp();
    let team_faces = load_nav_faces(&conn, now);
    let online_count = team_faces.len();
    let (stale, last_round_text) = freshness(&conn);
    let sort = if query.sort == "name" { "name" } else { "total" }.to_string();
    let template = ItemsTemplate {
        q: query.q,
        sort,
        items,
        team_faces,
        online_count,
        stale,
        last_round_text,
    };
    render(template)
}

pub async fn unsupported_json(State(state): State<AppState>) -> Response {
    let conn = state.db.lock().unwrap();
    match load_unsupported(&conn) {
        Ok(rows) => Json(rows).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn storage_page(State(state): State<AppState>) -> Response {
    let conn = state.db.lock().unwrap();
    let containers = match load_containers(&conn) {
        Ok(rows) => rows,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let unsupported = match load_unsupported(&conn) {
        Ok(rows) => rows,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let now = Utc::now().timestamp();
    let team_faces = load_nav_faces(&conn, now);
    let online_count = team_faces.len();
    let (stale, last_round_text) = freshness(&conn);
    render(StorageTemplate {
        containers,
        unsupported,
        team_faces,
        online_count,
        stale,
        last_round_text,
    })
}

pub async fn item_detail_page(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Response {
    let conn = state.db.lock().unwrap();
    let detail = match load_detail(&conn, &key) {
        Ok(Some(detail)) => detail,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let now = Utc::now().timestamp();
    let team_faces = load_nav_faces(&conn, now);
    let online_count = team_faces.len();
    let (stale, last_round_text) = freshness(&conn);
    let template = ItemDetailTemplate {
        key: detail.key,
        name: detail.name,
        initial: detail.initial,
        total: detail.total,
        stored: detail.stored,
        carried: detail.carried,
        containers: detail.containers,
        usage: detail.usage,
        team_faces,
        online_count,
        stale,
        last_round_text,
    };
    render(template)
}

fn render<T: Template>(template: T) -> Response {
    match template.render() {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub fn freshness(conn: &Connection) -> (bool, String) {
    let now = Utc::now().timestamp();
    match db::get_meta(conn, "last_received_at").ok().flatten() {
        None => (true, "never".to_string()),
        Some(value) => {
            let secs: i64 = value.parse().unwrap_or(0);
            let age = (now - secs).max(0);
            let text = if age < 60 {
                format!("{age}s ago")
            } else if age < 3600 {
                format!("{}m ago", age / 60)
            } else {
                format!("{}h ago", age / 3600)
            };
            (age > 300, text)
        }
    }
}

fn load_items(conn: &Connection, q: &str, sort: &str) -> rusqlite::Result<Vec<ItemRow>> {
    let stored = stored_totals(conn)?;
    let carried = carried_totals(conn)?;
    let mut stmt = conn.prepare("SELECT key, name FROM items")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let needle = q.to_lowercase();
    let mut items = Vec::new();
    for row in rows {
        let (key, name) = row?;
        if !needle.is_empty()
            && !key.to_lowercase().contains(&needle)
            && !name.to_lowercase().contains(&needle)
        {
            continue;
        }
        let s = stored.get(&key).copied().unwrap_or(0);
        let c = carried.get(&key).copied().unwrap_or(0);
        let initial = name
            .chars()
            .next()
            .map(|value| value.to_uppercase().to_string())
            .unwrap_or_default();
        items.push(ItemRow {
            key,
            name,
            total: s + c,
            stored: s,
            carried: c,
            initial,
        });
    }
    if sort == "name" {
        items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    } else {
        items.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.name.cmp(&b.name)));
    }
    Ok(items)
}

fn load_detail(conn: &Connection, key: &str) -> rusqlite::Result<Option<ItemDetail>> {
    let found: Option<String> = conn
        .query_row("SELECT name FROM items WHERE key = ?1", params![key], |row| {
            row.get(0)
        })
        .optional()?;
    let name = match found {
        Some(name) => name,
        None => return Ok(None),
    };
    let stored = stored_totals(conn)?.get(key).copied().unwrap_or(0);
    let carried = carried_totals(conn)?.get(key).copied().unwrap_or(0);
    let mut stmt = conn.prepare(
        "SELECT c.id, c.type, c.dimension, c.x, c.y, c.z, n.count, c.last_seen \
         FROM contents n JOIN containers c ON c.id = n.container_id \
         WHERE n.item_key = ?1 ORDER BY n.count DESC",
    )?;
    let container_rows = stmt.query_map(params![key], |row| {
        let dimension: Option<i64> = row.get(2)?;
        let x: Option<i64> = row.get(3)?;
        let y: Option<i64> = row.get(4)?;
        let z: Option<i64> = row.get(5)?;
        let place = match (dimension, x, y, z) {
            (Some(d), Some(x), Some(y), Some(z)) => format!("dim {d} at {x}, {y}, {z}"),
            _ => "-".to_string(),
        };
        Ok(ContainerRow {
            id: row.get(0)?,
            kind: row.get(1)?,
            dimension,
            x,
            y,
            z,
            count: row.get(6)?,
            last_seen: format_time(row.get::<_, i64>(7)?),
            place,
        })
    })?;
    let mut containers = Vec::new();
    for row in container_rows {
        containers.push(row?);
    }
    let mut stmt = conn.prepare(
        "SELECT hour, used, gained, was_in_stock FROM usage_hourly \
         WHERE item_key = ?1 ORDER BY hour DESC",
    )?;
    let usage_rows = stmt.query_map(params![key], |row| {
        let was: i64 = row.get(3)?;
        Ok(UsageRow {
            hour_key: row.get(0)?,
            hour: format_hour(row.get(0)?),
            used: row.get(1)?,
            gained: row.get(2)?,
            was_in_stock: was != 0,
            in_stock: if was != 0 { "yes" } else { "no" }.to_string(),
        })
    })?;
    let mut usage = Vec::new();
    for row in usage_rows {
        usage.push(row?);
    }
    let initial = name
        .chars()
        .next()
        .map(|value| value.to_uppercase().to_string())
        .unwrap_or_default();
    Ok(Some(ItemDetail {
        key: key.to_string(),
        name,
        total: stored + carried,
        stored,
        carried,
        containers,
        usage,
        initial,
    }))
}

pub(crate) fn load_nav_faces(conn: &Connection, now: i64) -> Vec<NavFace> {
    let mut faces = Vec::new();
    let Ok(mut stmt) = conn.prepare(
        "SELECT p.uuid, p.name FROM players p \
         JOIN browser_sessions s ON s.token = p.browser_token \
         WHERE p.browser_token IS NOT NULL AND p.online = 1 AND s.expires_at > ?1 \
         ORDER BY p.name COLLATE NOCASE",
    ) else {
        return faces;
    };
    let Ok(rows) = stmt.query_map(params![now], |row| {
        let uuid: String = row.get(0)?;
        let name: String = row.get(1)?;
        let initial = name
            .chars()
            .next()
            .map(|value| value.to_uppercase().to_string())
            .unwrap_or_default();
        Ok(NavFace { uuid, name, initial })
    }) else {
        return faces;
    };
    for row in rows {
        if let Ok(face) = row {
            faces.push(face);
        }
    }
    faces
}

fn place_text(
    dimension: Option<i64>,
    x: Option<i64>,
    y: Option<i64>,
    z: Option<i64>,
) -> String {
    match (dimension, x, y, z) {
        (Some(d), Some(x), Some(y), Some(z)) => format!("dim {d} at {x}, {y}, {z}"),
        _ => "-".to_string(),
    }
}

fn load_containers(conn: &Connection) -> rusqlite::Result<Vec<ContainerRow>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.type, c.dimension, c.x, c.y, c.z, \
         COALESCE((SELECT SUM(n.count) FROM contents n WHERE n.container_id = c.id), 0), \
         c.last_seen FROM containers c ORDER BY c.last_seen DESC, c.id",
    )?;
    let rows = stmt.query_map([], |row| {
        let dimension: Option<i64> = row.get(2)?;
        let x: Option<i64> = row.get(3)?;
        let y: Option<i64> = row.get(4)?;
        let z: Option<i64> = row.get(5)?;
        Ok(ContainerRow {
            id: row.get(0)?,
            kind: row.get(1)?,
            dimension,
            x,
            y,
            z,
            count: row.get(6)?,
            last_seen: format_time(row.get::<_, i64>(7)?),
            place: place_text(dimension, x, y, z),
        })
    })?;
    let mut containers = Vec::new();
    for row in rows {
        containers.push(row?);
    }
    Ok(containers)
}

fn load_unsupported(conn: &Connection) -> rusqlite::Result<Vec<UnsupportedRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, class, dimension, x, y, z, last_seen FROM unsupported \
         ORDER BY dimension, x, y, z, id",
    )?;
    let rows = stmt.query_map([], |row| {
        let dimension: Option<i64> = row.get(2)?;
        let x: Option<i64> = row.get(3)?;
        let y: Option<i64> = row.get(4)?;
        let z: Option<i64> = row.get(5)?;
        Ok(UnsupportedRow {
            id: row.get(0)?,
            class_name: row.get(1)?,
            dimension,
            x,
            y,
            z,
            place: place_text(dimension, x, y, z),
            last_seen: format_time(row.get::<_, i64>(6)?),
        })
    })?;
    let mut rows_out = Vec::new();
    for row in rows {
        rows_out.push(row?);
    }
    Ok(rows_out)
}

fn stored_totals(conn: &Connection) -> rusqlite::Result<BTreeMap<String, i64>> {
    let mut stmt = conn.prepare("SELECT item_key, SUM(count) FROM contents GROUP BY item_key")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (key, count) = row?;
        map.insert(key, count);
    }
    Ok(map)
}

fn carried_totals(conn: &Connection) -> rusqlite::Result<BTreeMap<String, i64>> {
    let mut stmt = conn.prepare("SELECT item_key, count FROM carried")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (key, count) = row?;
        map.insert(key, count);
    }
    Ok(map)
}

pub(crate) fn format_time(secs: i64) -> String {
    DateTime::from_timestamp(secs, 0)
        .map(|dt| dt.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|| secs.to_string())
}

fn format_hour(hour: i64) -> String {
    format_time(hour)
}
