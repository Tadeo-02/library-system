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
    let prices: Vec<_> = preview(conn, c)?
        .iter()
        .map(|l| (l.product_id, l.new_price_cents))
        .collect();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO price_change_batches (mode, value, note) VALUES (?1, ?2, ?3)",
        params![
            c.mode.as_str(),
            c.value,
            c.note.as_deref().filter(|n| !n.trim().is_empty())
        ],
    )?;
    let applied = set_prices(&tx, tx.last_insert_rowid(), &prices)?;
    tx.commit()?;
    Ok(applied)
}

/// Set each (product, price), logged under `batch_id`. Call it inside a transaction.
fn set_prices(tx: &Connection, batch_id: i64, prices: &[(i64, i64)]) -> Result<Applied> {
    // The price history trigger reads the batch id from here.
    tx.execute(
        "INSERT OR REPLACE INTO app_state (key, value) VALUES ('current_price_batch', ?1)",
        [batch_id],
    )?;
    let mut changed = 0;
    for &(id, price) in prices {
        changed += tx.execute(
            "UPDATE products SET price_cents = ?2, updated_at = datetime('now')
              WHERE id = ?1 AND price_cents <> ?2",
            [id, price],
        )?;
    }
    tx.execute(
        "DELETE FROM app_state WHERE key = 'current_price_batch'",
        [],
    )?;
    Ok(Applied { batch_id, changed })
}

/// One bulk change in the history.
#[derive(Debug, Clone, Serialize)]
pub struct Batch {
    pub id: i64,
    pub created_at: String,
    pub mode: String,
    pub value: i64,
    pub note: Option<String>,
    /// The change this one undid. `mode` and `value` mean nothing then.
    pub undoes: Option<i64>,
    /// Products whose price it changed.
    pub products: i64,
    /// How many of them are back at the price they had before it.
    pub back: i64,
}

/// The latest bulk changes, newest first.
pub fn history(conn: &Connection, limit: u32) -> Result<Vec<Batch>> {
    let mut stmt = conn.prepare(
        "SELECT b.id, b.created_at, b.mode, b.value, b.note, b.undoes,
                COUNT(*), SUM(p.price_cents = c.old_price_cents)
           FROM (SELECT * FROM price_change_batches x
                  WHERE EXISTS (SELECT 1 FROM price_changes WHERE batch_id = x.id)
                  ORDER BY id DESC LIMIT ?1) b
           JOIN price_changes c ON c.batch_id = b.id
           JOIN products p ON p.id = c.product_id
          GROUP BY b.id ORDER BY b.id DESC",
    )?;
    let rows = stmt.query_map([limit], |r| {
        Ok(Batch {
            id: r.get(0)?,
            created_at: r.get(1)?,
            mode: r.get(2)?,
            value: r.get(3)?,
            note: r.get(4)?,
            undoes: r.get(5)?,
            products: r.get(6)?,
            back: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[derive(Debug, Clone, Serialize)]
pub struct UndoLine {
    pub product_id: i64,
    pub title: String,
    pub current_price_cents: i64,
    /// The price before the change, the one undoing puts back.
    pub old_price_cents: i64,
    /// The price was changed again after the change being undone.
    pub changed_after: bool,
}

/// What undoing a bulk change would do, the ones that changed again first. Products that
/// already are at their old price are left out.
pub fn preview_undo(conn: &Connection, batch_id: i64) -> Result<Vec<UndoLine>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.title, p.price_cents, c.old_price_cents,
                p.price_cents <> c.new_price_cents AS changed_after
           FROM price_changes c JOIN products p ON p.id = c.product_id
          WHERE c.batch_id = ?1 AND p.price_cents <> c.old_price_cents
          ORDER BY changed_after DESC, p.title COLLATE NOCASE, p.id",
    )?;
    let rows = stmt.query_map([batch_id], |r| {
        Ok(UndoLine {
            product_id: r.get(0)?,
            title: r.get(1)?,
            current_price_cents: r.get(2)?,
            old_price_cents: r.get(3)?,
            changed_after: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Put back the prices from before a bulk change. It is saved as a new change, so it can be
/// undone too. Prices that changed again later stay, unless `overwrite`.
pub fn undo(conn: &Connection, batch_id: i64, overwrite: bool) -> Result<Applied> {
    let tx = conn.unchecked_transaction()?;
    let prices: Vec<_> = preview_undo(&tx, batch_id)?
        .iter()
        .filter(|l| overwrite || !l.changed_after)
        .map(|l| (l.product_id, l.old_price_cents))
        .collect();
    if prices.is_empty() {
        return Err(Error::Invalid("No hay precios para deshacer".into()));
    }
    tx.execute(
        "INSERT INTO price_change_batches (mode, value, undoes) VALUES ('set', 0, ?1)",
        [batch_id],
    )?;
    let applied = set_prices(&tx, tx.last_insert_rowid(), &prices)?;
    tx.commit()?;
    Ok(applied)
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
    fn undo_puts_prices_back_but_not_the_ones_changed_later() {
        let conn = open_in_memory().unwrap();
        let ids: Vec<_> = ["A", "B", "C"]
            .map(|t| create(&conn, &comic(t, "1", 1000, 0)).unwrap().id)
            .to_vec();
        let prices = || -> Vec<i64> {
            ids.iter()
                .map(|&id| get(&conn, id).unwrap().price_cents)
                .collect()
        };
        let change = BulkChange {
            product_ids: ids.clone(),
            mode: Mode::Percent,
            value: 1000,
            round_to_cents: None,
            note: None,
        };
        let raise = apply(&conn, &change).unwrap().batch_id;
        conn.execute(
            "UPDATE products SET price_cents = 5 WHERE id = ?1",
            [ids[2]],
        )
        .unwrap();

        let lines = preview_undo(&conn, raise).unwrap();
        assert_eq!(
            (lines[0].title.as_str(), lines[0].changed_after),
            ("C", true)
        );
        assert!(!lines[1].changed_after);

        let first = undo(&conn, raise, false).unwrap();
        assert_eq!((first.changed, prices()), (2, vec![1000, 1000, 5]));
        assert!(undo(&conn, raise, false).is_err()); // only C is left, and it changed later
        undo(&conn, raise, true).unwrap();
        assert_eq!(prices(), [1000, 1000, 1000]);

        // Undoing the undo brings the raise back.
        undo(&conn, first.batch_id, false).unwrap();
        assert_eq!(prices(), [1100, 1100, 1000]);

        let h = history(&conn, 50).unwrap();
        assert_eq!(h.len(), 4);
        assert_eq!((h[0].undoes, h[0].products), (Some(first.batch_id), 2));
        assert_eq!((h[3].undoes, h[3].products, h[3].back), (None, 3, 1));
        assert_eq!(history(&conn, 1).unwrap().len(), 1);
        assert!(undo(&conn, 999, true).is_err());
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
