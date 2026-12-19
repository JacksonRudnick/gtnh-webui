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
"#,
    r#"
ALTER TABLE players RENAME COLUMN email TO browser_token;
ALTER TABLE link_codes RENAME COLUMN email TO browser_token;
UPDATE players SET browser_token = NULL, linked_at = NULL;
DELETE FROM link_codes;
CREATE TABLE browser_sessions (
    token TEXT PRIMARY KEY,
    expires_at INTEGER NOT NULL
);
CREATE INDEX link_codes_expires_at ON link_codes(expires_at);
CREATE INDEX link_codes_browser_token ON link_codes(browser_token);
CREATE INDEX browser_sessions_expires_at ON browser_sessions(expires_at);
"#,
    r#"
CREATE TABLE tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL DEFAULT 'Open',
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated INTEGER NOT NULL,
    done_at INTEGER,
    revision INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE task_people (
    task_id INTEGER NOT NULL,
    player_uuid TEXT NOT NULL,
    PRIMARY KEY (task_id, player_uuid)
);
CREATE TABLE task_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id INTEGER NOT NULL,
    task_title TEXT NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX task_log_task_id ON task_log(task_id);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_existing_stage7_database_and_resets_email_links() {
        let mut conn = Connection::open_in_memory().unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..3] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 3).unwrap();
        tx.execute(
            "INSERT INTO items (key, name, ore) VALUES ('a:1:0', 'Thing', '[]')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO players (uuid, name, email, linked_at, status, online, last_seen) \
             VALUES ('u1', 'Alice', 'alice@example.com', 10, 'mining', 1, 20)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO link_codes (code, email, expires_at) VALUES ('ABC123', 'bob@example.com', 30)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO faces (uuid, png, fetched_at) VALUES ('u1', ?1, 30)",
            params![vec![1u8, 2, 3]],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO unsupported (id, class, dimension, x, y, z, last_seen) \
             VALUES ('0:1:2:3', 'example.Machine', 0, 1, 2, 3, 30)",
            [],
        )
        .unwrap();
        tx.commit().unwrap();

        migrate(&mut conn).unwrap();

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 5);
        let (name, token, status): (String, Option<String>, String) = conn
            .query_row(
                "SELECT name, browser_token, status FROM players WHERE uuid = 'u1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(name, "Alice");
        assert_eq!(token, None);
        assert_eq!(status, "mining");
        let codes: i64 = conn
            .query_row("SELECT COUNT(*) FROM link_codes", [], |row| row.get(0))
            .unwrap();
        assert_eq!(codes, 0);
        let faces: i64 = conn
            .query_row("SELECT COUNT(*) FROM faces", [], |row| row.get(0))
            .unwrap();
        assert_eq!(faces, 1);
        let unsupported: i64 = conn
            .query_row("SELECT COUNT(*) FROM unsupported", [], |row| row.get(0))
            .unwrap();
        assert_eq!(unsupported, 1);
        conn.execute(
            "INSERT INTO browser_sessions (token, expires_at) VALUES ('t1', 100)",
            [],
        )
        .unwrap();
    }
}
