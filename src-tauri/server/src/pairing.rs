//! Pairing a PC with the server, and checking its token on every request.
//!
//! Whoever runs the server makes a one-time code with `library-server pair-code`. It lasts 15 minutes. The
//! PC sends it once, with its name, and gets a token it keeps. The server stores only the token's SHA-256.
//! After 5 wrong codes in a row, every open code stops working, so a code can't be guessed.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use library_db::error::{Error, Result};

/// No 0/O or 1/I, so a code read aloud can't be typed wrong. 32 letters: a random byte maps evenly.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LEN: usize = 8;
pub const CODE_MINUTES: i64 = 15;
pub const MAX_WRONG_CODES: i64 = 5;
const MAX_NAME: usize = 60;

pub const WRONG_CODE: &str =
    "El código no es válido o ya venció. Pedir uno nuevo a quien administra el servidor.";
pub const TOO_MANY_TRIES: &str = "Demasiados códigos incorrectos: se anularon todos. Pedir uno nuevo a quien administra el servidor.";

/// A new one-time code, shown as `ABCD-EFGH`. Making one resets the count of wrong codes.
pub fn new_code(conn: &Connection) -> Result<String> {
    let mut bytes = [0u8; CODE_LEN];
    getrandom::fill(&mut bytes)
        .map_err(|e| Error::Invalid(format!("Sin azar del sistema: {e}")))?;
    let code: String = bytes
        .iter()
        .map(|b| ALPHABET[usize::from(b % 32)] as char)
        .collect();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM server_pairing_codes WHERE expires_at <= datetime('now')",
        [],
    )?;
    tx.execute(
        "INSERT INTO server_pairing_codes (code_hash, expires_at)
         VALUES (?1, datetime('now', ?2))",
        params![hash(&code), format!("+{CODE_MINUTES} minutes")],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO server_state (key, value) VALUES ('wrong_codes', 0)",
        [],
    )?;
    tx.commit()?;
    Ok(format!("{}-{}", &code[..4], &code[4..]))
}

#[derive(Debug, Serialize)]
pub struct Paired {
    pub device_id: i64,
    /// Send it as `Authorization: Bearer <token>`. It is shown only this once.
    pub token: String,
}

/// Trade a code for a token. A code works once.
pub fn pair(conn: &Connection, code: &str, name: &str) -> Result<Paired> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(Error::Invalid(format!(
            "El nombre de la PC tiene que tener entre 1 y {MAX_NAME} letras"
        )));
    }
    let code: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let tx = conn.unchecked_transaction()?;
    let used = tx.execute(
        "DELETE FROM server_pairing_codes WHERE code_hash = ?1 AND expires_at > datetime('now')",
        [hash(&code)],
    )?;
    if used == 0 {
        let wrong: i64 = tx.query_row(
            "INSERT INTO server_state (key, value) VALUES ('wrong_codes', 1)
             ON CONFLICT (key) DO UPDATE SET value = value + 1
             RETURNING value",
            [],
            |r| r.get(0),
        )?;
        let message = if wrong >= MAX_WRONG_CODES {
            tx.execute("DELETE FROM server_pairing_codes", [])?;
            TOO_MANY_TRIES
        } else {
            WRONG_CODE
        };
        // The count must stay even though the pairing failed.
        tx.commit()?;
        return Err(Error::Invalid(message.into()));
    }
    let token = crate::random_hex(32)?;
    tx.execute(
        "INSERT INTO server_devices (name, token_hash) VALUES (?1, ?2)",
        params![name, hash(&token)],
    )?;
    let device_id = tx.last_insert_rowid();
    tx.execute(
        "INSERT OR REPLACE INTO server_state (key, value) VALUES ('wrong_codes', 0)",
        [],
    )?;
    tx.commit()?;
    Ok(Paired { device_id, token })
}

/// The paired PC this token belongs to.
pub fn device_for(conn: &Connection, token: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM server_devices WHERE token_hash = ?1",
            [hash(token)],
            |r| r.get(0),
        )
        .optional()?)
}

#[derive(Debug, Serialize)]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub paired_at: String,
    /// When it last downloaded changes. `None`: never.
    pub last_sync_at: Option<String>,
}

pub fn devices(conn: &Connection) -> Result<Vec<Device>> {
    let mut stmt =
        conn.prepare("SELECT id, name, paired_at, last_sync_at FROM server_devices ORDER BY id")?;
    let rows = stmt.query_map([], |r| {
        Ok(Device {
            id: r.get(0)?,
            name: r.get(1)?,
            paired_at: r.get(2)?,
            last_sync_at: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Take a PC's token away, for a PC that was lost or replaced.
pub fn unpair(conn: &Connection, id: i64) -> Result<()> {
    match conn.execute("DELETE FROM server_devices WHERE id = ?1", [id])? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

pub fn mark_synced(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "UPDATE server_devices SET last_sync_at = datetime('now') WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

fn hash(secret: &str) -> String {
    Sha256::digest(secret.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
