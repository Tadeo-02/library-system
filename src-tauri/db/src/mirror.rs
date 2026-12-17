//! The PC's copy of the server in online mode (decision 0009, plan in `docs/arquitectura-2-pcs.md`).
//!
//! The server logs each row it writes with a change number (`server/src/changes.rs`). A PC downloads pages of
//! changes and applies them here. The copy is a mirror: same rows, same ids. The PC never writes those tables
//! on its own in online mode; its sales wait in `local_outbox` (`outbox.rs`).

use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};

/// A table both sides copy.
#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    /// A product's list (`product_tags`, `product_contributors`): rows without a rowid, keyed by
    /// `product_id`. A change sends the product's whole list.
    pub by_product: bool,
}

impl Table {
    /// The column a change is keyed by.
    pub fn key(&self) -> &'static str {
        if self.by_product {
            "product_id"
        } else {
            "rowid"
        }
    }
}

/// The shop's tables: the ones that travel between the server and the PCs. Left out: `app_state`, which only
/// holds a value for the length of one transaction (`prices.rs`); `server_*`, the server's own; and
/// `local_*`, each PC's own.
pub fn synced_tables(conn: &Connection) -> Result<Vec<Table>> {
    let mut stmt = conn.prepare(
        "SELECT name, sql LIKE '%WITHOUT ROWID%',
                EXISTS (SELECT 1 FROM pragma_table_info(s.name) WHERE name = 'product_id')
           FROM sqlite_schema s
          WHERE type = 'table'
            AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'
            AND name NOT LIKE 'server\\_%' ESCAPE '\\'
            AND name NOT LIKE 'local\\_%' ESCAPE '\\'
            AND name <> 'app_state'
          ORDER BY name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, bool>(1)?,
            r.get::<_, bool>(2)?,
        ))
    })?;
    let mut tables = Vec::new();
    for row in rows {
        let (name, without_rowid, has_product) = row?;
        if without_rowid && !has_product {
            return Err(Error::Invalid(format!(
                "La tabla {name} no tiene rowid ni product_id: no se pueden mandar sus cambios"
            )));
        }
        tables.push(Table {
            name,
            by_product: without_rowid,
        });
    }
    Ok(tables)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    /// The change number. Ask for the next ones with `since` = the page's `next`.
    pub seq: i64,
    pub table: String,
    /// The row's rowid. For a product's list, the product's id.
    pub key: i64,
    /// The row as it is now, by column name. `null`: the row was deleted, or the table is a product's list.
    pub row: Option<Map<String, Value>>,
    /// Only for a product's list: every row it has now, maybe none. They replace the PC's rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Map<String, Value>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    /// Names the server's database. Another one means another server: download everything again.
    pub epoch: String,
    pub changes: Vec<Change>,
    /// The highest change number in this page: send it as `since` next time.
    pub next: i64,
    /// More changes wait after this page.
    pub more: bool,
}

/// Which server this copy comes from, and the last change number applied. `None`: never synced.
pub fn state(conn: &Connection) -> Result<Option<(String, i64)>> {
    let get = |key: &str| -> Result<Option<SqlValue>> {
        Ok(conn
            .query_row("SELECT value FROM local_sync WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    };
    match (get("epoch")?, get("seq")?) {
        (Some(SqlValue::Text(epoch)), Some(SqlValue::Integer(seq))) => Ok(Some((epoch, seq))),
        _ => Ok(None),
    }
}

/// Forget where the copy was, so the next sync downloads everything.
pub fn reset(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM local_sync", [])?;
    Ok(())
}

/// Apply pages of changes, in order, in one transaction. `full`: the pages hold everything from change 0,
/// and replace the whole copy. Either all of it is applied or nothing.
///
/// The rows come already worked out by the server, so the copy's own triggers (stock from movements, price
/// history) must not run again: they are taken off for the transaction and put back as they were.
pub fn apply(conn: &Connection, pages: &[Page], full: bool) -> Result<()> {
    let Some(last) = pages.last() else {
        return Ok(());
    };
    if pages.iter().any(|p| p.epoch != last.epoch) {
        return Err(Error::Invalid(
            "El servidor cambió mientras se bajaban los cambios".into(),
        ));
    }
    let tables = synced_tables(conn)?;
    let tx = conn.unchecked_transaction()?;
    // Rows can come in any order: links are checked at the end.
    tx.pragma_update(None, "defer_foreign_keys", true)?;
    let triggers: Vec<(String, String)> = {
        let mut stmt = tx.prepare(
            "SELECT name, sql FROM sqlite_schema
              WHERE type = 'trigger' AND name NOT LIKE 'server\\_%' ESCAPE '\\'",
        )?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (name, _) in &triggers {
        tx.execute_batch(&format!("DROP TRIGGER {}", quote(name)))?;
    }
    if full {
        for t in &tables {
            tx.execute(&format!("DELETE FROM {}", quote(&t.name)), [])?;
        }
    }
    for page in pages {
        for change in &page.changes {
            // A table this version of the app doesn't have: the version check makes this rare.
            let Some(table) = tables.iter().find(|t| t.name == change.table) else {
                continue;
            };
            apply_change(&tx, table, change)?;
        }
    }
    for (_, sql) in &triggers {
        tx.execute_batch(sql)?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO local_sync (key, value) VALUES ('epoch', ?1), ('seq', ?2)",
        rusqlite::params![last.epoch, last.next],
    )?;
    tx.commit()?;
    Ok(())
}

fn apply_change(tx: &Connection, table: &Table, change: &Change) -> Result<()> {
    let t = quote(&table.name);
    let columns = columns(tx, &table.name)?;
    if table.by_product {
        tx.execute(
            &format!("DELETE FROM {t} WHERE product_id = ?1"),
            [change.key],
        )?;
        for row in change.rows.iter().flatten() {
            insert(tx, &t, &columns, row)?;
        }
        return Ok(());
    }
    let Some(row) = &change.row else {
        tx.execute(&format!("DELETE FROM {t} WHERE rowid = ?1"), [change.key])?;
        return Ok(());
    };
    // Update in place, never delete and insert: deleting a sale or a product would take its lines,
    // tags and authors with it (ON DELETE CASCADE).
    let (names, values) = known(&columns, row);
    if names.is_empty() {
        return Err(Error::Invalid(format!(
            "Un cambio de {} no trae columnas conocidas",
            table.name
        )));
    }
    let set = names
        .iter()
        .enumerate()
        .map(|(i, n)| format!("{} = ?{}", quote(n), i + 1))
        .collect::<Vec<_>>()
        .join(", ");
    let mut params = values.clone();
    params.push(SqlValue::Integer(change.key));
    let updated = tx.execute(
        &format!("UPDATE {t} SET {set} WHERE rowid = ?{}", params.len()),
        params_from_iter(params),
    )?;
    if updated == 0 {
        insert(tx, &t, &columns, row)?;
    }
    Ok(())
}

fn insert(tx: &Connection, t: &str, columns: &[String], row: &Map<String, Value>) -> Result<()> {
    let (names, values) = known(columns, row);
    let list = names
        .iter()
        .map(|n| quote(n))
        .collect::<Vec<_>>()
        .join(", ");
    let marks = (1..=names.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    tx.execute(
        &format!("INSERT INTO {t} ({list}) VALUES ({marks})"),
        params_from_iter(values),
    )?;
    Ok(())
}

/// The row's columns that the table has here, with their values.
fn known(columns: &[String], row: &Map<String, Value>) -> (Vec<String>, Vec<SqlValue>) {
    row.iter()
        .filter(|(name, _)| columns.contains(name))
        .map(|(name, v)| {
            let v = match v {
                Value::Null => SqlValue::Null,
                Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
                Value::Number(n) => n
                    .as_i64()
                    .map(SqlValue::Integer)
                    .or_else(|| n.as_f64().map(SqlValue::Real))
                    .unwrap_or(SqlValue::Null),
                Value::String(s) => SqlValue::Text(s.clone()),
                other => SqlValue::Text(other.to_string()),
            };
            (name.clone(), v)
        })
        .unzip()
}

fn columns(conn: &Connection, table: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached("SELECT name FROM pragma_table_info(?1)")?;
    let names = stmt.query_map([table], |r| r.get(0))?;
    Ok(names.collect::<rusqlite::Result<_>>()?)
}

pub fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
