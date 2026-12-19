use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{format_time, freshness, load_nav_faces, NavFace};
use crate::auth::{cookie_value, same_origin, SESSION_COOKIE};
use crate::forms::{parse_body, redirect, wants_form};
use crate::AppState;

const TITLE_MAX_CHARS: usize = 100;
const NOTE_MAX_CHARS: usize = 2000;
const DONE_HIDE_SECONDS: i64 = 7 * 24 * 3600;
const ACTIVITY_LIMIT: i64 = 50;

#[derive(Serialize)]
pub struct TaskPerson {
    pub uuid: String,
    pub name: String,
    #[serde(skip)]
    pub initial: String,
}

#[derive(Serialize)]
pub struct TaskRow {
    pub id: i64,
    pub title: String,
    pub note: String,
    pub state: String,
    pub created_by: String,
    pub created_by_name: String,
    pub created_at: String,
    pub updated: String,
    pub done_at: Option<String>,
    pub revision: i64,
    pub people: Vec<TaskPerson>,
    #[serde(skip)]
    pub joined: bool,
    #[serde(skip)]
    pub can_edit: bool,
}

#[derive(Serialize)]
pub struct TaskLogRow {
    pub id: i64,
    pub task_id: i64,
    pub task_title: String,
    pub actor: String,
    pub actor_name: String,
    pub action: String,
    pub created_at: String,
}

#[derive(Deserialize)]
pub struct TasksQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Template)]
#[template(path = "tasks.html")]
struct TasksTemplate {
    tasks: Vec<TaskRow>,
    team_faces: Vec<NavFace>,
    online_count: usize,
    q: String,
    linked_uuid: Option<String>,
    linked_name: Option<String>,
    admin_unlocked: bool,
    can_edit: bool,
    activity: Vec<TaskLogRow>,
    error_text: Option<String>,
    message_text: Option<String>,
    stale: bool,
    last_round_text: String,
}

struct Actor {
    uuid: Option<String>,
    name: Option<String>,
    admin: bool,
}

impl Actor {
    fn can_edit(&self) -> bool {
        self.uuid.is_some() || self.admin
    }

    fn log_actor(&self) -> String {
        self.uuid
            .clone()
            .unwrap_or_else(|| "admin".to_string())
    }
}

pub async fn tasks_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TasksQuery>,
) -> Response {
    let now = Utc::now().timestamp();
    let conn = state.db.lock().unwrap();
    let actor = match load_actor(&conn, &state, &headers, now) {
        Ok(actor) => actor,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let q = query.q.trim().to_string();
    let tasks = match load_tasks(&conn, &q, actor.uuid.as_deref(), actor.can_edit(), now) {
        Ok(tasks) => tasks,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let activity = match load_activity(&conn) {
        Ok(activity) => activity,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let team_faces = load_nav_faces(&conn, now);
    let online_count = team_faces.len();
    let (stale, last_round_text) = freshness(&conn);
    let template = TasksTemplate {
        tasks,
        team_faces,
        online_count,
        q,
        linked_uuid: actor.uuid.clone(),
        linked_name: actor.name.clone(),
        admin_unlocked: actor.admin,
        can_edit: actor.can_edit(),
        activity,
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

pub async fn tasks_json(State(state): State<AppState>, Query(query): Query<TasksQuery>) -> Response {
    let now = Utc::now().timestamp();
    let conn = state.db.lock().unwrap();
    let q = query.q.trim().to_string();
    match load_tasks(&conn, &q, None, false, now) {
        Ok(tasks) => Json(tasks).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn create_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    let now = Utc::now().timestamp();
    let mut conn = state.db.lock().unwrap();
    let actor = match load_actor(&conn, &state, &headers, now) {
        Ok(actor) => actor,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !actor.can_edit() {
        return forbidden(&headers);
    }
    let fields = match parse_body(&headers, &body) {
        Ok(fields) => fields,
        Err(()) => return task_error(&headers, StatusCode::BAD_REQUEST, "bad_request", "bad request"),
    };
    let title = match validate_title(fields.get("title").map(String::as_str).unwrap_or("")) {
        Ok(title) => title,
        Err(reason) => return task_error(&headers, StatusCode::BAD_REQUEST, "bad_title", reason),
    };
    let note = match validate_note(fields.get("note").map(String::as_str).unwrap_or("")) {
        Ok(note) => note,
        Err(reason) => return task_error(&headers, StatusCode::BAD_REQUEST, "bad_note", reason),
    };
    let tx = match conn.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let id = match create_task_tx(&tx, &title, &note, &actor, now) {
        Ok(id) => id,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if tx.commit().is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if wants_form(&headers) {
        redirect("/tasks?message=created")
    } else {
        Json(json!({ "ok": true, "id": id })).into_response()
    }
}

fn create_task_tx(
    tx: &Transaction,
    title: &str,
    note: &str,
    actor: &Actor,
    now: i64,
) -> rusqlite::Result<i64> {
    tx.execute(
        "INSERT INTO tasks (title, note, state, created_by, created_at, updated, done_at) \
         VALUES (?1, ?2, 'Open', ?3, ?4, ?4, NULL)",
        params![title, note, actor.log_actor(), now],
    )?;
    let id = tx.last_insert_rowid();
    insert_log(tx, id, title, &actor.log_actor(), "created task", now)?;
    Ok(id)
}

pub async fn update_task(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    let fields = match parse_body(&headers, &body) {
        Ok(fields) => fields,
        Err(()) => return task_error(&headers, StatusCode::BAD_REQUEST, "bad_request", "bad request"),
    };
    if fields.get("action").map(String::as_str) == Some("delete") {
        return delete_task_impl(&state, id, &headers).await;
    }
    let now = Utc::now().timestamp();
    let mut conn = state.db.lock().unwrap();
    let actor = match load_actor(&conn, &state, &headers, now) {
        Ok(actor) => actor,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !actor.can_edit() {
        return forbidden(&headers);
    }
    let tx = match conn.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let result = update_task_tx(&tx, id, &fields, &actor, now);
    match result {
        Ok(UpdateOutcome::Updated) => {
            if tx.commit().is_err() {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            if wants_form(&headers) {
                redirect("/tasks?message=updated")
            } else {
                Json(json!({ "ok": true })).into_response()
            }
        }
        Ok(UpdateOutcome::Unchanged) => {
            let _ = tx.rollback();
            if wants_form(&headers) {
                redirect("/tasks")
            } else {
                Json(json!({ "ok": true })).into_response()
            }
        }
        Ok(UpdateOutcome::Conflict) => {
            let _ = tx.rollback();
            task_error(&headers, StatusCode::CONFLICT, "stale", "task changed since you opened it")
        }
        Ok(UpdateOutcome::NotFound) => {
            let _ = tx.rollback();
            task_error(&headers, StatusCode::NOT_FOUND, "missing_task", "task not found")
        }
        Ok(UpdateOutcome::Invalid(reason)) => {
            let _ = tx.rollback();
            task_error(&headers, StatusCode::BAD_REQUEST, "bad_task", reason)
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

enum UpdateOutcome {
    Updated,
    Unchanged,
    Conflict,
    NotFound,
    Invalid(&'static str),
}

fn update_task_tx(
    tx: &Transaction,
    id: i64,
    fields: &HashMap<String, String>,
    actor: &Actor,
    now: i64,
) -> rusqlite::Result<UpdateOutcome> {
    let existing: Option<(String, String, String, Option<i64>, i64)> = tx
        .query_row(
            "SELECT title, note, state, done_at, revision FROM tasks WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .optional()?;
    let (old_title, old_note, old_state, old_done_at, old_revision) = match existing {
        Some(existing) => existing,
        None => return Ok(UpdateOutcome::NotFound),
    };
    if let Some(expected) = fields.get("revision") {
        let expected = match expected.trim().parse::<i64>() {
            Ok(value) => value,
            Err(_) => return Ok(UpdateOutcome::Invalid("invalid revision")),
        };
        if expected != old_revision {
            return Ok(UpdateOutcome::Conflict);
        }
    }
    let title = if fields.contains_key("title") {
        match validate_title(fields.get("title").map(String::as_str).unwrap_or("")) {
            Ok(value) => value,
            Err(reason) => return Ok(UpdateOutcome::Invalid(reason)),
        }
    } else {
        old_title.clone()
    };
    let note = if fields.contains_key("note") {
        match validate_note(fields.get("note").map(String::as_str).unwrap_or("")) {
            Ok(value) => value,
            Err(reason) => return Ok(UpdateOutcome::Invalid(reason)),
        }
    } else {
        old_note.clone()
    };
    let state = if fields.contains_key("state") {
        match validate_state(fields.get("state").map(String::as_str).unwrap_or("")) {
            Ok(value) => value.to_string(),
            Err(reason) => return Ok(UpdateOutcome::Invalid(reason)),
        }
    } else {
        old_state.clone()
    };
    let mut changes = Vec::new();
    if title != old_title {
        changes.push("title".to_string());
    }
    if note != old_note {
        changes.push("note".to_string());
    }
    if state != old_state {
        changes.push(format!("state {} -> {}", old_state, state));
    }
    if changes.is_empty() {
        return Ok(UpdateOutcome::Unchanged);
    }
    let done_at = if state == "Done" {
        if old_state == "Done" && old_done_at.is_some() {
            old_done_at
        } else {
            Some(now)
        }
    } else {
        None
    };
    tx.execute(
        "UPDATE tasks SET title = ?1, note = ?2, state = ?3, updated = ?4, done_at = ?5, \
         revision = revision + 1 WHERE id = ?6",
        params![title, note, state, now, done_at, id],
    )?;
    insert_log(
        tx,
        id,
        &title,
        &actor.log_actor(),
        &format!("changed {}", changes.join(", ")),
        now,
    )?;
    Ok(UpdateOutcome::Updated)
}

pub async fn delete_task(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Response {
    delete_task_impl(&state, id, &headers).await
}

async fn delete_task_impl(state: &AppState, id: i64, headers: &HeaderMap) -> Response {
    if !same_origin(headers) {
        return cross_origin();
    }
    let now = Utc::now().timestamp();
    let mut conn = state.db.lock().unwrap();
    let actor = match load_actor(&conn, state, headers, now) {
        Ok(actor) => actor,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !actor.can_edit() {
        return forbidden(headers);
    }
    let tx = match conn.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let title: Option<String> = match tx
        .query_row(
            "SELECT title FROM tasks WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
    {
        Ok(value) => value,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let title = match title {
        Some(title) => title,
        None => {
            let _ = tx.rollback();
            return task_error(headers, StatusCode::NOT_FOUND, "missing_task", "task not found");
        }
    };
    if insert_log(&tx, id, &title, &actor.log_actor(), "deleted task", now).is_err()
        || tx
            .execute("DELETE FROM task_people WHERE task_id = ?1", params![id])
            .is_err()
        || tx.execute("DELETE FROM tasks WHERE id = ?1", params![id]).is_err()
        || tx.commit().is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if wants_form(headers) {
        redirect("/tasks?message=deleted")
    } else {
        Json(json!({ "ok": true })).into_response()
    }
}

pub async fn task_people(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    let fields = match parse_body(&headers, &body) {
        Ok(fields) => fields,
        Err(()) => return task_error(&headers, StatusCode::BAD_REQUEST, "bad_request", "bad request"),
    };
    if fields.get("action").map(String::as_str) == Some("leave") {
        leave_task_impl(&state, id, &headers, &fields).await
    } else {
        join_task_impl(&state, id, &headers).await
    }
}

pub async fn leave_task_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !same_origin(&headers) {
        return cross_origin();
    }
    let fields = parse_body(&headers, &body).unwrap_or_default();
    leave_task_impl(&state, id, &headers, &fields).await
}

async fn join_task_impl(state: &AppState, id: i64, headers: &HeaderMap) -> Response {
    let now = Utc::now().timestamp();
    let mut conn = state.db.lock().unwrap();
    let actor = match load_actor(&conn, state, headers, now) {
        Ok(actor) => actor,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let uuid = match &actor.uuid {
        Some(uuid) => uuid.clone(),
        None => return forbidden(headers),
    };
    let tx = match conn.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let task: Option<(String, String)> = match tx
        .query_row(
            "SELECT title, state FROM tasks WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
    {
        Ok(value) => value,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let (title, old_state) = match task {
        Some(task) => task,
        None => {
            let _ = tx.rollback();
            return task_error(headers, StatusCode::NOT_FOUND, "missing_task", "task not found");
        }
    };
    let inserted = match tx.execute(
        "INSERT OR IGNORE INTO task_people (task_id, player_uuid) VALUES (?1, ?2)",
        params![id, uuid],
    ) {
        Ok(count) => count,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if inserted > 0 {
        let (state, action) = if old_state == "Open" {
            ("Working", "joined task (Open -> Working)")
        } else {
            (old_state.as_str(), "joined task")
        };
        if tx
            .execute(
                "UPDATE tasks SET state = ?1, updated = ?2, revision = revision + 1, \
                 done_at = CASE WHEN ?1 = 'Done' THEN done_at ELSE NULL END WHERE id = ?3",
                params![state, now, id],
            )
            .is_err()
            || insert_log(&tx, id, &title, &actor.log_actor(), action, now).is_err()
        {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    if tx.commit().is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if wants_form(headers) {
        redirect("/tasks?message=joined")
    } else {
        Json(json!({ "ok": true })).into_response()
    }
}

async fn leave_task_impl(
    state: &AppState,
    id: i64,
    headers: &HeaderMap,
    fields: &HashMap<String, String>,
) -> Response {
    let now = Utc::now().timestamp();
    let mut conn = state.db.lock().unwrap();
    let actor = match load_actor(&conn, state, headers, now) {
        Ok(actor) => actor,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let requested_uuid = fields
        .get("uuid")
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty());
    let target_uuid = match (&actor.uuid, actor.admin, requested_uuid) {
        (Some(self_uuid), _, Some(requested)) if actor.admin && requested != *self_uuid => requested,
        (Some(self_uuid), _, _) => self_uuid.clone(),
        (None, true, Some(requested)) => requested,
        _ => return forbidden(headers),
    };
    let tx = match conn.transaction() {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let task: Option<(String, String)> = match tx
        .query_row(
            "SELECT title, state FROM tasks WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
    {
        Ok(value) => value,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let (title, _) = match task {
        Some(task) => task,
        None => {
            let _ = tx.rollback();
            return task_error(headers, StatusCode::NOT_FOUND, "missing_task", "task not found");
        }
    };
    let removed = match tx.execute(
        "DELETE FROM task_people WHERE task_id = ?1 AND player_uuid = ?2",
        params![id, target_uuid],
    ) {
        Ok(count) => count,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if removed > 0 {
        let action = if actor.uuid.as_deref() == Some(target_uuid.as_str()) {
            "left task".to_string()
        } else {
            let name: Option<String> = tx
                .query_row(
                    "SELECT name FROM players WHERE uuid = ?1",
                    params![target_uuid],
                    |row| row.get(0),
                )
                .optional()
                .unwrap_or(None);
            format!("removed {}", name.unwrap_or(target_uuid))
        };
        if tx
            .execute(
                "UPDATE tasks SET updated = ?1, revision = revision + 1 WHERE id = ?2",
                params![now, id],
            )
            .is_err()
            || insert_log(&tx, id, &title, &actor.log_actor(), &action, now).is_err()
        {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    if tx.commit().is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if wants_form(headers) {
        redirect("/tasks?message=left")
    } else {
        Json(json!({ "ok": true })).into_response()
    }
}

fn load_actor(
    conn: &Connection,
    state: &AppState,
    headers: &HeaderMap,
    now: i64,
) -> rusqlite::Result<Actor> {
    let uuid = cookie_value(headers, SESSION_COOKIE);
    let player = match uuid {
        Some(token) => conn
            .query_row(
                "SELECT p.uuid, p.name FROM players p \
                 JOIN browser_sessions s ON s.token = p.browser_token \
                 WHERE p.browser_token = ?1 AND s.expires_at > ?2",
                params![token, now],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?,
        None => None,
    };
    let admin = state.auth.admin_unlocked(headers);
    let (uuid, name) = match player {
        Some((uuid, name)) => (Some(uuid), Some(name)),
        None => (None, None),
    };
    Ok(Actor { uuid, name, admin })
}

fn load_tasks(
    conn: &Connection,
    q: &str,
    linked_uuid: Option<&str>,
    can_edit: bool,
    now: i64,
) -> rusqlite::Result<Vec<TaskRow>> {
    let names = load_names(conn)?;
    let mut tuples: Vec<TaskTuple> = Vec::new();
    if q.is_empty() {
        let cutoff = now - DONE_HIDE_SECONDS;
        let mut stmt = conn.prepare(
            "SELECT id, title, note, state, created_by, created_at, updated, done_at, revision \
             FROM tasks WHERE state <> 'Done' OR done_at IS NULL OR done_at >= ?1 \
             ORDER BY updated DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![cutoff], task_tuple)?;
        for row in rows {
            tuples.push(row?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT id, title, note, state, created_by, created_at, updated, done_at, revision \
             FROM tasks ORDER BY updated DESC, id DESC",
        )?;
        let rows = stmt.query_map([], task_tuple)?;
        for row in rows {
            tuples.push(row?);
        }
        let needle = q.to_lowercase();
        tuples.retain(|tuple| {
            tuple.1.to_lowercase().contains(&needle) || tuple.2.to_lowercase().contains(&needle)
        });
    }
    let mut people_by_task = load_people_all(conn)?;
    let mut tasks = Vec::with_capacity(tuples.len());
    for tuple in tuples {
        let id = tuple.0;
        let people = people_by_task.remove(&id).unwrap_or_default();
        tasks.push(build_task_row(tuple, &names, people, linked_uuid, can_edit));
    }
    Ok(tasks)
}

type TaskTuple = (i64, String, String, String, String, i64, i64, Option<i64>, i64);

fn task_tuple(row: &rusqlite::Row) -> rusqlite::Result<TaskTuple> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
    ))
}

fn build_task_row(
    row: TaskTuple,
    names: &HashMap<String, String>,
    people: Vec<TaskPerson>,
    linked_uuid: Option<&str>,
    can_edit: bool,
) -> TaskRow {
    let (id, title, note, state, created_by, created_at, updated, done_at, revision) = row;
    let joined = linked_uuid
        .map(|uuid| people.iter().any(|person| person.uuid == uuid))
        .unwrap_or(false);
    TaskRow {
        id,
        title,
        note,
        state,
        created_by_name: display_name(names, &created_by),
        created_by,
        created_at: format_time(created_at),
        updated: format_time(updated),
        done_at: done_at.map(format_time),
        revision,
        people,
        joined,
        can_edit,
    }
}

fn load_people_all(conn: &Connection) -> rusqlite::Result<HashMap<i64, Vec<TaskPerson>>> {
    let mut stmt = conn.prepare(
        "SELECT tp.task_id, tp.player_uuid, COALESCE(p.name, tp.player_uuid) \
         FROM task_people tp LEFT JOIN players p ON p.uuid = tp.player_uuid \
         ORDER BY tp.task_id, 3 COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |row| {
        let task_id: i64 = row.get(0)?;
        let uuid: String = row.get(1)?;
        let name: String = row.get(2)?;
        let initial = name
            .chars()
            .next()
            .map(|value| value.to_uppercase().to_string())
            .unwrap_or_default();
        Ok((task_id, TaskPerson { uuid, name, initial }))
    })?;
    let mut grouped: HashMap<i64, Vec<TaskPerson>> = HashMap::new();
    for row in rows {
        let (task_id, person) = row?;
        grouped.entry(task_id).or_default().push(person);
    }
    Ok(grouped)
}

fn load_activity(conn: &Connection) -> rusqlite::Result<Vec<TaskLogRow>> {
    let names = load_names(conn)?;
    let mut stmt = conn.prepare(
        "SELECT id, task_id, task_title, actor, action, created_at \
         FROM task_log ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![ACTIVITY_LIMIT], |row| {
        let actor: String = row.get(3)?;
        Ok(TaskLogRow {
            id: row.get(0)?,
            task_id: row.get(1)?,
            task_title: row.get(2)?,
            actor_name: display_name(&names, &actor),
            actor,
            action: row.get(4)?,
            created_at: format_time(row.get(5)?),
        })
    })?;
    let mut activity = Vec::new();
    for row in rows {
        activity.push(row?);
    }
    Ok(activity)
}

fn load_names(conn: &Connection) -> rusqlite::Result<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT uuid, name FROM players")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    let mut names = HashMap::new();
    for row in rows {
        let (uuid, name) = row?;
        names.insert(uuid, name);
    }
    Ok(names)
}

fn display_name(names: &HashMap<String, String>, actor: &str) -> String {
    if actor == "admin" {
        "admin".to_string()
    } else {
        names.get(actor).cloned().unwrap_or_else(|| actor.to_string())
    }
}

fn insert_log(
    tx: &Transaction,
    task_id: i64,
    task_title: &str,
    actor: &str,
    action: &str,
    now: i64,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO task_log (task_id, task_title, actor, action, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![task_id, task_title, actor, action, now],
    )?;
    Ok(())
}

fn validate_title(value: &str) -> Result<String, &'static str> {
    let title = value.trim();
    if title.is_empty() {
        return Err("title is required");
    }
    if title.chars().count() > TITLE_MAX_CHARS {
        return Err("title must be 100 characters or less");
    }
    Ok(title.to_string())
}

fn validate_note(value: &str) -> Result<String, &'static str> {
    let note = value.trim();
    if note.chars().count() > NOTE_MAX_CHARS {
        return Err("note must be 2000 characters or less");
    }
    Ok(note.to_string())
}

fn validate_state(value: &str) -> Result<&'static str, &'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "open" => Ok("Open"),
        "working" => Ok("Working"),
        "done" => Ok("Done"),
        _ => Err("state must be Open, Working, or Done"),
    }
}

fn task_error(headers: &HeaderMap, status: StatusCode, code: &str, reason: &str) -> Response {
    if wants_form(headers) {
        redirect(&format!("/tasks?error={code}"))
    } else {
        (status, Json(json!({ "ok": false, "reason": reason }))).into_response()
    }
}

fn forbidden(headers: &HeaderMap) -> Response {
    task_error(headers, StatusCode::FORBIDDEN, "login_required", "link your account or unlock admin")
}

fn cross_origin() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({ "ok": false, "reason": "cross-origin request rejected" })),
    )
        .into_response()
}

fn render<T: Template>(template: T) -> Response {
    match template.render() {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn error_text(code: String) -> String {
    match code.as_str() {
        "bad_title" => "Title must be 1 to 100 characters.",
        "bad_note" => "Note must be 2000 characters or fewer.",
        "bad_task" => "Check the title, note, and state.",
        "bad_request" => "Bad request.",
        "login_required" => "Link your account or unlock admin first.",
        "missing_task" => "Task not found.",
        "wrong_password" => "Wrong admin password.",
        "rate_limited" => "Too many requests. Try again in a minute.",
        "stale" => "That task changed since you opened it. Reload and try again.",
        _ => "",
    }
    .to_string()
}

fn message_text(code: String) -> String {
    match code.as_str() {
        "created" => "Task created.",
        "updated" => "Task updated.",
        "deleted" => "Task deleted.",
        "joined" => "Joined task.",
        "left" => "Left task.",
        "admin_unlocked" => "Admin actions unlocked for 12 hours.",
        _ => "",
    }
    .to_string()
}
