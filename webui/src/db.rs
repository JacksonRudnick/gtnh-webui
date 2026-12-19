use rusqlite::{params, Connection, OptionalExtension};

const MIGRATIONS: &[&str] = &[r#"
CREATE TABLE items (
    key TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    ore TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE containers (
    id TEXT PRIMARY KEY,
    type TEXT NOT NULL,
    dimension INTEGER,
    x INTEGER,
    y INTEGER,
    z INTEGER,
    last_seen INTEGER NOT NULL
);
CREATE TABLE contents (
    container_id TEXT NOT NULL,
    item_key TEXT NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (container_id, item_key)
);
CREATE TABLE carried (
    item_key TEXT PRIMARY KEY,
    count INTEGER NOT NULL
);
CREATE TABLE baselines (
    item_key TEXT PRIMARY KEY,
    accepted INTEGER NOT NULL,
    previous INTEGER NOT NULL
);
CREATE TABLE usage_hourly (
    item_key TEXT NOT NULL,
    hour INTEGER NOT NULL,
    used INTEGER NOT NULL,
    gained INTEGER NOT NULL,
    was_in_stock INTEGER NOT NULL,
    PRIMARY KEY (item_key, hour)
);
CREATE TABLE active_hours (
    hour INTEGER PRIMARY KEY,
    players_online INTEGER NOT NULL,
    any_change INTEGER NOT NULL
);
CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#,
    r#"
CREATE TABLE unsupported (
    id TEXT PRIMARY KEY,
    class TEXT NOT NULL,
    dimension INTEGER,
    x INTEGER,
    y INTEGER,
    z INTEGER,
    last_seen INTEGER NOT NULL
);
"#,
    r#"
CREATE TABLE players (
    uuid TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    email TEXT UNIQUE,
    linked_at INTEGER,
    status TEXT NOT NULL DEFAULT '',
    online INTEGER NOT NULL DEFAULT 0,
    last_seen INTEGER
);
CREATE TABLE link_codes (
    code TEXT PRIMARY KEY,
    email TEXT NOT NULL,
    expires_at INTEGER NOT NULL
);
CREATE TABLE faces (
    uuid TEXT PRIMARY KEY,
    png BLOB NOT NULL,
    fetched_at INTEGER NOT NULL
);
"#];

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    for (index, sql) in MIGRATIONS.iter().enumerate() {
        let target = (index + 1) as i64;
        if version >= target {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", target)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn get_meta(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |row| row.get(0))
        .optional()
}

pub fn set_meta(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
