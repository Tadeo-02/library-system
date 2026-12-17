//! The change log PCs download from: every row the server writes gets a new change number.
//!
//! Triggers on every synced table write the table and rowid into `server_changes`, with a number that only
//! goes up. A row keeps only its latest entry, so the log never holds more entries than rows. A PC asks for
//! everything after the last number it has, and gets each changed row as it is now, or `null` if it is gone.

use rusqlite::Connection;
use rusqlite::types::ValueRef;
use serde_json::{Map, Value};

use library_db::error::Result;
use library_db::mirror::quote;
pub use library_db::mirror::{Change, Page, Table, synced_tables};

/// The server's own tables. They are not part of the shop's data, so PCs never get them.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS server_state (
    key   TEXT PRIMARY KEY,
    value
);
CREATE TABLE IF NOT EXISTS server_changes (
    seq    INTEGER PRIMARY KEY AUTOINCREMENT, -- never reused, so a PC never misses a change
    tbl    TEXT    NOT NULL,
    row_id INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS server_changes_row ON server_changes (tbl, row_id);
CREATE TABLE IF NOT EXISTS server_devices (
    id           INTEGER PRIMARY KEY,
    name         TEXT    NOT NULL,
    token_hash   TEXT    NOT NULL UNIQUE,      -- SHA-256 of the token: the token itself is never stored
    paired_at    TEXT    NOT NULL DEFAULT (datetime('now')),
    last_sync_at TEXT                          -- last download of changes (stock rule 14)
);
CREATE TABLE IF NOT EXISTS server_pairing_codes (
    code_hash  TEXT PRIMARY KEY,
    expires_at TEXT NOT NULL
);
-- Answers to changes sent with an `x-request-id`: the same id again gets the same answer, and the change is
-- not made twice (a PC that lost the answer sends it again). Kept 7 days.
CREATE TABLE IF NOT EXISTS server_requests (
    id         TEXT PRIMARY KEY,
    response   TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
";

/// Create the server's tables and the change triggers. Safe to run on every start.
///
/// A table without triggers yet (a new server, a new table, or one a migration rebuilt) gets every row
/// logged, so PCs download it whole. That is also how a shop's data from Local mode starts on the server.
pub fn setup(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(SCHEMA)?;
    for table in synced_tables(&tx)? {
        let t = &table.name;
        let key = table.key();
        let names: Vec<String> = ["insert", "update", "delete"]
            .iter()
            .map(|e| format!("server_log_{t}_{e}"))
            .collect();
        let present: i64 = tx.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'trigger' AND name IN (?1, ?2, ?3)",
            rusqlite::params![names[0], names[1], names[2]],
            |r| r.get(0),
        )?;
        if present == 3 {
            continue;
        }
        // Some or none: start the table over.
        for name in &names {
            tx.execute_batch(&format!("DROP TRIGGER IF EXISTS {}", quote(name)))?;
        }
        let q = quote(t);
        let lit = t.replace('\'', "''");
        for (event, row) in [("INSERT", "NEW"), ("UPDATE", "NEW"), ("DELETE", "OLD")] {
            let name = quote(&format!("server_log_{t}_{}", event.to_lowercase()));
            tx.execute_batch(&format!(
                "CREATE TRIGGER {name} AFTER {event} ON {q} BEGIN
                     DELETE FROM server_changes WHERE tbl = '{lit}' AND row_id = {row}.{key};
                     INSERT INTO server_changes (tbl, row_id) VALUES ('{lit}', {row}.{key});
                 END;"
            ))?;
        }
        // Entries of deleted rows stay: a PC that is behind still has to learn they are gone.
        tx.execute(
            &format!(
                "DELETE FROM server_changes WHERE tbl = ?1 AND row_id IN (SELECT {key} FROM {q})"
            ),
            [t],
        )?;
        tx.execute(
            &format!(
                "INSERT INTO server_changes (tbl, row_id) SELECT DISTINCT ?1, {key} FROM {q} ORDER BY 2"
            ),
            [t],
        )?;
    }
    // Names this database. A new server (one rebuilt from a PC's copy) gets a new one, and its change
    // numbers start again: a PC that sees another epoch downloads everything again.
    tx.execute(
        "INSERT OR IGNORE INTO server_state (key, value) VALUES ('epoch', ?1)",
        [crate::random_hex(16)?],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn epoch(conn: &Connection) -> Result<String> {
    Ok(conn.query_row(
        "SELECT value FROM server_state WHERE key = 'epoch'",
        [],
        |r| r.get(0),
    )?)
}

/// Changes after number `since`, oldest first, at most `limit`.
///
/// Rows come as they are now, so a page can hold part of a write that a later page finishes. A PC should
/// keep asking while `more` is true and apply all the pages in one transaction.
pub fn since(conn: &Connection, since: i64, limit: u32) -> Result<Page> {
    let tables = synced_tables(conn)?;
    let mut stmt = conn.prepare_cached(
        "SELECT seq, tbl, row_id FROM server_changes WHERE seq > ?1 ORDER BY seq LIMIT ?2",
    )?;
    let mut entries: Vec<(i64, String, i64)> = stmt
        .query_map(rusqlite::params![since, i64::from(limit) + 1], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let more = entries.len() > limit as usize;
    entries.truncate(limit as usize);
    let next = entries.last().map_or(since, |e| e.0).max(since);
    let mut changes = Vec::with_capacity(entries.len());
    for (seq, name, key) in entries {
        // A table a later migration dropped: nothing to send.
        let Some(table) = tables.iter().find(|t| t.name == name) else {
            continue;
        };
        let found = rows(conn, table, key)?;
        let (row, rows) = if table.by_product {
            (None, Some(found))
        } else {
            (found.into_iter().next(), None)
        };
        changes.push(Change {
            seq,
            table: name,
            key,
            row,
            rows,
        });
    }
    Ok(Page {
        epoch: epoch(conn)?,
        changes,
        next,
        more,
    })
}

/// The rows of `table` whose key is `key`, by column name.
fn rows(conn: &Connection, table: &Table, key: i64) -> Result<Vec<Map<String, Value>>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT * FROM {} WHERE {} = ?1",
        quote(&table.name),
        table.key()
    ))?;
    let names: Vec<String> = stmt.column_names().map(String::from).collect();
    let rows = stmt.query_map([key], |r| {
        let mut map = Map::with_capacity(names.len());
        for (i, name) in names.iter().enumerate() {
            let v = match r.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => Value::from(n),
                ValueRef::Real(f) => Value::from(f),
                ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).into_owned()),
                // The shop's schema has no blobs.
                ValueRef::Blob(_) => {
                    return Err(rusqlite::Error::InvalidColumnType(
                        i,
                        name.clone(),
                        rusqlite::types::Type::Blob,
                    ));
                }
            };
            map.insert(name.clone(), v);
        }
        Ok(map)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
