//! Bulk price changes (client request): pick many products, then set one
//! price, add/subtract an amount, or raise/lower by a percentage.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::db::products;
use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// New price = value (cents).
    Set,
    /// New price = old + value (cents, may be negative).
    Amount,
    /// New price = old * (1 + value / 10000). Value in basis points: 1000 = +10%.
    Percent,
}

impl Mode {
    fn as_str(self) -> &'static str {
        match self {
            Mode::Set => "set",
            Mode::Amount => "amount",
            Mode::Percent => "percent",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct BulkChange {
    pub product_ids: Vec<i64>,
    pub mode: Mode,
    pub value: i64,
    /// Round the result to a multiple of this many cents (e.g. 10 or 50).
    /// None or 1 = exact cents.
    pub round_to_cents: Option<i64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewLine {
    pub product_id: i64,
    pub title: String,
    pub old_price_cents: i64,
    pub new_price_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub batch_id: i64,
    pub changed: usize,
}

/// Integer division rounding half away from zero.
fn div_round(n: i64, d: i64) -> i64 {
    if (n < 0) ^ (d < 0) {
        (n - d / 2) / d
    } else {
        (n + d / 2) / d
    }
}

pub fn new_price(old: i64, mode: Mode, value: i64, round_to: Option<i64>) -> Result<i64> {
    let raw = match mode {
        Mode::Set => value,
        Mode::Amount => old + value,
        Mode::Percent => div_round(old * (10_000 + value), 10_000),
    };
    let step = round_to.unwrap_or(1).max(1);
    let price = div_round(raw, step) * step;
    if price < 0 {
        return Err(Error::Invalid(format!(
            "Un precio de $ {} quedaría por debajo de cero",
            old / 100
        )));
    }
    Ok(price)
}

/// What the change would do, without saving anything.
pub fn preview(conn: &Connection, c: &BulkChange) -> Result<Vec<PreviewLine>> {
    if c.product_ids.is_empty() {
        return Err(Error::Invalid("Elegir al menos un producto".into()));
    }
    if c.mode == Mode::Percent && c.value <= -10_000 {
        return Err(Error::Invalid(
            "No se puede bajar un precio 100% o más".into(),
        ));
    }
    c.product_ids
        .iter()
        .map(|&id| {
            let p = products::get(conn, id)?;
            Ok(PreviewLine {
                product_id: id,
                new_price_cents: new_price(p.price_cents, c.mode, c.value, c.round_to_cents)?,
                title: p.title,
                old_price_cents: p.price_cents,
            })
        })
        .collect()
}

/// Apply the change to every product in one transaction. All or nothing.
/// Each price change is logged in `price_changes` under one batch.
pub fn apply(conn: &Connection, c: &BulkChange) -> Result<Applied> {
    let lines = preview(conn, c)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO price_change_batches (mode, value, note) VALUES (?1, ?2, ?3)",
        params![
            c.mode.as_str(),
            c.value,
            c.note.as_deref().filter(|n| !n.trim().is_empty())
        ],
    )?;
    let batch_id = tx.last_insert_rowid();
    // The price history trigger reads the batch id from here.
    tx.execute(
        "INSERT OR REPLACE INTO app_state (key, value) VALUES ('current_price_batch', ?1)",
        [batch_id],
    )?;
    let mut changed = 0;
    for l in &lines {
        changed += tx.execute(
            "UPDATE products SET price_cents = ?2, updated_at = datetime('now')
              WHERE id = ?1 AND price_cents <> ?2",
            params![l.product_id, l.new_price_cents],
        )?;
    }
    tx.execute(
        "DELETE FROM app_state WHERE key = 'current_price_batch'",
        [],
    )?;
    tx.commit()?;
    Ok(Applied { batch_id, changed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::db::products::{create, get, tests::comic};

    #[test]
    fn computes_new_prices() {
        assert_eq!(new_price(499, Mode::Set, 599, None).unwrap(), 599);
        assert_eq!(new_price(499, Mode::Amount, 100, None).unwrap(), 599);
        assert_eq!(new_price(499, Mode::Amount, -100, None).unwrap(), 399);
        assert_eq!(new_price(1000, Mode::Percent, 1000, None).unwrap(), 1100);
        assert_eq!(new_price(499, Mode::Percent, 1000, None).unwrap(), 549); // 548.9
        assert_eq!(new_price(1000, Mode::Percent, -2500, None).unwrap(), 750);
        assert_eq!(new_price(499, Mode::Percent, 1000, Some(50)).unwrap(), 550);
        assert_eq!(new_price(1234, Mode::Amount, 0, Some(100)).unwrap(), 1200);
        assert!(new_price(100, Mode::Amount, -200, None).is_err());
    }

    #[test]
    fn applies_to_all_selected_in_one_batch() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("A", "1", 499, 0)).unwrap();
        let b = create(&conn, &comic("B", "1", 499, 0)).unwrap();
        let c = create(&conn, &comic("C", "1", 999, 0)).unwrap();
        let change = BulkChange {
            product_ids: vec![a.id, b.id],
            mode: Mode::Percent,
            value: 1000,
            round_to_cents: None,
            note: Some("Distributor raise".into()),
        };
        let res = apply(&conn, &change).unwrap();
        assert_eq!(res.changed, 2);
        assert_eq!(get(&conn, a.id).unwrap().price_cents, 549);
        assert_eq!(get(&conn, b.id).unwrap().price_cents, 549);
        assert_eq!(get(&conn, c.id).unwrap().price_cents, 999);
        let in_batch: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM price_changes WHERE batch_id = ?1",
                [res.batch_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(in_batch, 2);
        // Later single edits are not tagged with the old batch.
        conn.execute("UPDATE products SET price_cents = 1 WHERE id = ?1", [c.id])
            .unwrap();
        let untagged: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM price_changes WHERE product_id = ?1 AND batch_id IS NULL",
                [c.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(untagged, 1);
    }

    #[test]
    fn nothing_changes_if_one_product_would_go_negative() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("A", "1", 500, 0)).unwrap();
        let b = create(&conn, &comic("B", "1", 100, 0)).unwrap();
        let change = BulkChange {
            product_ids: vec![a.id, b.id],
            mode: Mode::Amount,
            value: -200,
            round_to_cents: None,
            note: None,
        };
        assert!(apply(&conn, &change).is_err());
        assert_eq!(get(&conn, a.id).unwrap().price_cents, 500);
        assert!(
            preview(
                &conn,
                &BulkChange {
                    product_ids: vec![],
                    ..change
                }
            )
            .is_err()
        );
    }
}
