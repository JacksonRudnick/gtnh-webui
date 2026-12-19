use std::collections::{BTreeMap, BTreeSet};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use chrono::DateTime;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Deserialize;

use crate::db;
use crate::AppState;

#[derive(Deserialize)]
pub struct Round {
    pub session: String,
    pub round: i64,
    pub full: bool,
    pub time: String,
    pub players_online: i64,
    #[serde(default)]
    pub containers: Vec<ContainerIn>,
    #[serde(default)]
    pub removed: Vec<RemovedIn>,
    #[serde(default)]
    pub carried: Vec<ItemCount>,
    #[serde(default)]
    pub rebase: bool,
    #[serde(default)]
    pub new_items: Vec<NewItem>,
    #[serde(default)]
    pub unsupported: Vec<UnsupportedIn>,
    #[serde(default)]
    pub complete: bool,
}

#[derive(Deserialize)]
pub struct ContainerIn {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub items: Vec<ItemCount>,
}

#[derive(Deserialize)]
pub struct RemovedIn {
    pub id: String,
}

#[derive(Deserialize)]
pub struct ItemCount {
    pub key: String,
    pub count: i64,
}

#[derive(Deserialize)]
pub struct NewItem {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub ore: Vec<String>,
}

#[derive(Deserialize)]
pub struct UnsupportedIn {
    pub id: String,
    #[serde(rename = "class")]
    pub class_name: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Accepted,
    Conflict,
    BadRequest(&'static str),
}

pub async fn handle_round(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    if !authorized(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED;
    }
    let round: Round = match serde_json::from_slice(&body) {
        Ok(round) => round,
        Err(_) => return StatusCode::BAD_REQUEST,
    };
    let mut conn = state.db.lock().unwrap();
    match apply_round(&mut conn, &round) {
        Ok(Outcome::Accepted) => StatusCode::OK,
        Ok(Outcome::Conflict) => StatusCode::CONFLICT,
        Ok(Outcome::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(err) => {
            eprintln!(
                "Ingest failed for session {} round {}: {}",
                round.session, round.round, err
            );
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

fn authorized(headers: &HeaderMap, token: &str) -> bool {
    let expected = format!("Bearer {token}");
    match headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
    {
        Some(value) => constant_time_eq(value.as_bytes(), expected.as_bytes()),
        None => false,
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn round_time_seconds(round: &Round) -> Option<i64> {
    DateTime::parse_from_rfc3339(&round.time)
        .ok()
        .map(|time| time.timestamp())
}

pub fn apply_round(conn: &mut Connection, round: &Round) -> rusqlite::Result<Outcome> {
    if !round.complete {
        return Ok(Outcome::BadRequest("missing complete marker"));
    }
    let time_secs = match round_time_seconds(round) {
        Some(secs) => secs,
        None => return Ok(Outcome::BadRequest("bad time")),
    };
    let last_session = db::get_meta(conn, "session")?;
    let last_round: i64 = db::get_meta(conn, "last_round")?
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let same_session = last_session.as_deref() == Some(round.session.as_str())
        && !(round.full && round.round == 1 && last_round > 0);
    if !same_session {
        if !round.full {
            return Ok(Outcome::Conflict);
        }
    } else if round.round <= last_round {
        return Ok(Outcome::Conflict);
    } else if !round.full && round.round != last_round + 1 {
        return Ok(Outcome::Conflict);
    }

    let tx = conn.transaction()?;
    for item in &round.new_items {
        let ore = serde_json::to_string(&item.ore).unwrap_or_else(|_| "[]".to_string());
        let name = if item.name.trim().is_empty() {
            item.key.as_str()
        } else {
            item.name.as_str()
        };
        tx.execute(
            "INSERT INTO items (key, name, ore) VALUES (?1, ?2, ?3) \
             ON CONFLICT(key) DO UPDATE SET name = excluded.name, ore = excluded.ore",
            params![item.key, name, ore],
        )?;
    }
    if round.full {
        tx.execute("DELETE FROM contents", [])?;
        tx.execute("DELETE FROM containers", [])?;
        tx.execute("DELETE FROM carried", [])?;
    } else {
        for removed in &round.removed {
            tx.execute("DELETE FROM contents WHERE container_id = ?1", params![removed.id])?;
            tx.execute("DELETE FROM containers WHERE id = ?1", params![removed.id])?;
        }
        tx.execute("DELETE FROM carried", [])?;
    }
    for container in &round.containers {
        let location_id = container.location.as_deref().unwrap_or(container.id.as_str());
        let (dim, x, y, z) = parse_position(location_id);
        tx.execute(
            "INSERT INTO containers (id, type, dimension, x, y, z, last_seen) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(id) DO UPDATE SET type = excluded.type, dimension = excluded.dimension, \
             x = excluded.x, y = excluded.y, z = excluded.z, last_seen = excluded.last_seen",
            params![container.id, container.kind, dim, x, y, z, time_secs],
        )?;
        tx.execute("DELETE FROM contents WHERE container_id = ?1", params![container.id])?;
        for item in &container.items {
            if item.count <= 0 {
                continue;
            }
            ensure_item_key(&tx, &item.key)?;
            tx.execute(
                "INSERT INTO contents (container_id, item_key, count) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(container_id, item_key) DO UPDATE SET count = excluded.count",
                params![container.id, item.key, item.count],
            )?;
        }
    }
    for item in &round.carried {
        if item.count <= 0 {
            continue;
        }
        ensure_item_key(&tx, &item.key)?;
        tx.execute(
            "INSERT INTO carried (item_key, count) VALUES (?1, ?2) \
             ON CONFLICT(item_key) DO UPDATE SET count = excluded.count",
            params![item.key, item.count],
        )?;
    }
    tx.execute("DELETE FROM unsupported", [])?;
    for entry in &round.unsupported {
        let (dim, x, y, z) = parse_position(&entry.id);
        tx.execute(
            "INSERT INTO unsupported (id, class, dimension, x, y, z, last_seen) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(id) DO UPDATE SET class = excluded.class, dimension = excluded.dimension, \
             x = excluded.x, y = excluded.y, z = excluded.z, last_seen = excluded.last_seen",
            params![entry.id, entry.class_name, dim, x, y, z, time_secs],
        )?;
    }
    apply_usage(&tx, round, time_secs)?;
    db::set_meta(&tx, "session", &round.session)?;
    db::set_meta(&tx, "last_round", &round.round.to_string())?;
    db::set_meta(
        &tx,
        "last_received_at",
        &chrono::Utc::now().timestamp().to_string(),
    )?;
    tx.commit()?;
    Ok(Outcome::Accepted)
}

fn ensure_item_key(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO items (key, name, ore) VALUES (?1, ?1, '[]') ON CONFLICT(key) DO NOTHING",
        params![key],
    )?;
    Ok(())
}

fn parse_position(id: &str) -> (Option<i64>, Option<i64>, Option<i64>, Option<i64>) {
    let parts: Vec<&str> = id.split(':').collect();
    if parts.len() == 4 {
        if let (Ok(dim), Ok(x), Ok(y), Ok(z)) = (
            parts[0].parse(),
            parts[1].parse(),
            parts[2].parse(),
            parts[3].parse(),
        ) {
            return (Some(dim), Some(x), Some(y), Some(z));
        }
    }
    (None, None, None, None)
}

fn apply_usage(tx: &Transaction, round: &Round, time_secs: i64) -> rusqlite::Result<()> {
    let totals = totals(tx)?;
    let baselines = load_baselines(tx)?;

    let mut keys = BTreeSet::new();
    keys.extend(totals.keys().cloned());
    keys.extend(baselines.keys().cloned());

    let hour = time_secs.div_euclid(3600) * 3600;
    let reset = round.full || round.rebase;
    let changed = !reset
        && keys.iter().any(|key| {
            let now = totals.get(key).copied().unwrap_or(0);
            let before = baselines.get(key).map(|(_, previous)| *previous).unwrap_or(0);
            now != before
        });

    let mut updates = Vec::new();
    let mut any_delta = false;
    for key in &keys {
        let now = totals.get(key).copied().unwrap_or(0);
        let (mut accepted, previous) = baselines.get(key).copied().unwrap_or((0, 0));
        let mut used = 0i64;
        let mut gained = 0i64;
        if reset {
            accepted = now;
        } else if previous < accepted && now < accepted {
            used = accepted - previous.max(now);
            accepted = previous.max(now);
        } else if previous > accepted && now > accepted {
            gained = previous.min(now) - accepted;
            accepted = previous.min(now);
        }
        if used > 0 || gained > 0 {
            any_delta = true;
        }
        updates.push((key.clone(), accepted, now, used, gained));
    }

    let any_change = changed || any_delta;
    let active_now = round.players_online > 0 || any_change;
    if active_now {
        tx.execute(
            "INSERT INTO active_hours (hour, players_online, any_change) VALUES (?1, ?2, ?3) \
             ON CONFLICT(hour) DO UPDATE SET players_online = MAX(players_online, excluded.players_online), \
             any_change = MAX(any_change, excluded.any_change)",
            params![hour, round.players_online, any_change as i64],
        )?;
    }
    let hour_active = active_now || has_active_hour(tx, hour)?;

    for (key, accepted, now, used, gained) in updates {
        tx.execute(
            "INSERT INTO baselines (item_key, accepted, previous) VALUES (?1, ?2, ?3) \
             ON CONFLICT(item_key) DO UPDATE SET accepted = excluded.accepted, previous = excluded.previous",
            params![key, accepted, now],
        )?;
        if hour_active && (now > 0 || used > 0 || gained > 0) {
            tx.execute(
                "INSERT INTO usage_hourly (item_key, hour, used, gained, was_in_stock) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(item_key, hour) DO UPDATE SET used = used + excluded.used, \
                 gained = gained + excluded.gained, \
                 was_in_stock = MAX(was_in_stock, excluded.was_in_stock)",
                params![key, hour, used, gained, (now > 0) as i64],
            )?;
        }
    }
    Ok(())
}

fn totals(tx: &Transaction) -> rusqlite::Result<BTreeMap<String, i64>> {
    let mut totals = BTreeMap::new();
    let mut stmt = tx.prepare("SELECT item_key, SUM(count) FROM contents GROUP BY item_key")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?;
    for row in rows {
        let (key, count) = row?;
        *totals.entry(key).or_insert(0) += count;
    }
    drop(stmt);
    let mut stmt = tx.prepare("SELECT item_key, count FROM carried")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?;
    for row in rows {
        let (key, count) = row?;
        *totals.entry(key).or_insert(0) += count;
    }
    Ok(totals)
}

fn load_baselines(tx: &Transaction) -> rusqlite::Result<BTreeMap<String, (i64, i64)>> {
    let mut map = BTreeMap::new();
    let mut stmt = tx.prepare("SELECT item_key, accepted, previous FROM baselines")?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            (row.get::<_, i64>(1)?, row.get::<_, i64>(2)?),
        ))
    })?;
    for row in rows {
        let (key, pair) = row?;
        map.insert(key, pair);
    }
    Ok(map)
}


fn has_active_hour(conn: &Connection, hour: i64) -> rusqlite::Result<bool> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT hour FROM active_hours WHERE hour = ?1",
            params![hour],
            |row| row.get(0),
        )
        .optional()?;
    Ok(exists.is_some())
}
