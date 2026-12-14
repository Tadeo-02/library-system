use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::db::products::{self, Product};
use crate::error::{Error, Result};

/// Manual stock reasons. Sales write their own movements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Purchase,
    Return,
    Adjustment,
    Loss,
}

impl Reason {
    fn as_str(self) -> &'static str {
        match self {
            Reason::Purchase => "purchase",
            Reason::Return => "return",
            Reason::Adjustment => "adjustment",
            Reason::Loss => "loss",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Movement {
    pub id: i64,
    pub qty_delta: i64,
    pub reason: String,
    pub sale_id: Option<i64>,
    pub note: Option<String>,
    pub created_at: String,
}

/// Add or remove stock. Purchases and returns must add, losses must remove,
/// adjustments go either way. Stock can never drop below zero.
pub fn adjust(
    conn: &Connection,
    product_id: i64,
    delta: i64,
    reason: Reason,
    note: Option<String>,
) -> Result<Product> {
    if delta == 0 {
        return Err(Error::Invalid("La cantidad no puede ser cero".into()));
    }
    match reason {
        Reason::Purchase | Reason::Return if delta < 0 => {
            return Err(Error::Invalid(
                "Las compras y devoluciones suman stock".into(),
            ));
        }
        Reason::Loss if delta > 0 => {
            return Err(Error::Invalid("Una pérdida resta stock".into()));
        }
        _ => {}
    }
    let tx = conn.unchecked_transaction()?;
    let current = products::get(&tx, product_id)?.stock_qty;
    if current + delta < 0 {
        return Err(Error::Invalid(format!(
            "Solo hay {current} en stock, no se pueden sacar {}",
            -delta
        )));
    }
    tx.execute(
        "INSERT INTO stock_movements (product_id, qty_delta, reason, note) VALUES (?1, ?2, ?3, ?4)",
        params![
            product_id,
            delta,
            reason.as_str(),
            note.filter(|n| !n.trim().is_empty())
        ],
    )?;
    tx.commit()?;
    products::get(conn, product_id)
}

pub fn movements(conn: &Connection, product_id: i64, limit: u32) -> Result<Vec<Movement>> {
    let mut stmt = conn.prepare(
        "SELECT id, qty_delta, reason, sale_id, note, created_at FROM stock_movements
          WHERE product_id = ?1 ORDER BY id DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![product_id, limit], |r| {
        Ok(Movement {
            id: r.get(0)?,
            qty_delta: r.get(1)?,
            reason: r.get(2)?,
            sale_id: r.get(3)?,
            note: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A movement typed by hand, with its product, for the history.
#[derive(Debug, Clone, Serialize)]
pub struct Manual {
    pub id: i64,
    pub title: String,
    pub qty_delta: i64,
    pub reason: String,
    pub note: Option<String>,
    pub created_at: String,
    /// The movement this one undid.
    pub undoes: Option<i64>,
    pub undone: bool,
}

/// The latest movements typed by hand, newest first. Sales have their own history.
pub fn history(conn: &Connection, limit: u32) -> Result<Vec<Manual>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, p.title, m.qty_delta, m.reason, m.note, m.created_at, m.undoes,
                EXISTS (SELECT 1 FROM stock_movements u WHERE u.undoes = m.id)
           FROM stock_movements m JOIN products p ON p.id = m.product_id
          WHERE m.sale_id IS NULL AND m.reason <> 'initial'
          ORDER BY m.id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], |r| {
        Ok(Manual {
            id: r.get(0)?,
            title: r.get(1)?,
            qty_delta: r.get(2)?,
            reason: r.get(3)?,
            note: r.get(4)?,
            created_at: r.get(5)?,
            undoes: r.get(6)?,
            undone: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Cancel a movement typed by hand with the opposite one. Nothing is deleted.
pub fn undo(conn: &Connection, id: i64) -> Result<Product> {
    let tx = conn.unchecked_transaction()?;
    let (product_id, delta, undone): (i64, i64, bool) = tx
        .query_row(
            "SELECT product_id, qty_delta,
                    EXISTS (SELECT 1 FROM stock_movements u WHERE u.undoes = m.id)
               FROM stock_movements m
              WHERE id = ?1 AND sale_id IS NULL AND reason <> 'initial'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    if undone {
        return Err(Error::Invalid("Ese movimiento ya se deshizo".into()));
    }
    let p = products::get(&tx, product_id)?;
    if p.stock_qty < delta {
        return Err(Error::Invalid(format!(
            "\"{}\": solo hay {} en stock, no se pueden sacar {delta}",
            p.title, p.stock_qty
        )));
    }
    tx.execute(
        "INSERT INTO stock_movements (product_id, qty_delta, reason, note, undoes)
         VALUES (?1, ?2, 'adjustment', ?3, ?4)",
        params![
            product_id,
            -delta,
            format!("Deshace el movimiento #{id}"),
            id
        ],
    )?;
    tx.commit()?;
    products::get(conn, product_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::db::products::{create, tests::comic};

    #[test]
    fn purchase_and_loss_change_stock_and_log_movements() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 399, 2)).unwrap();
        assert_eq!(
            adjust(&conn, p.id, 10, Reason::Purchase, None)
                .unwrap()
                .stock_qty,
            12
        );
        assert_eq!(
            adjust(&conn, p.id, -1, Reason::Loss, Some("damaged".into()))
                .unwrap()
                .stock_qty,
            11
        );
        let m = movements(&conn, p.id, 10).unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!((m[0].qty_delta, m[0].reason.as_str()), (-1, "loss"));
    }

    #[test]
    fn undo_adds_the_opposite_movement_once() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 399, 2)).unwrap();
        adjust(&conn, p.id, 10, Reason::Purchase, None).unwrap();
        let purchase = history(&conn, 50).unwrap()[0].id;
        assert_eq!(undo(&conn, purchase).unwrap().stock_qty, 2);
        assert!(undo(&conn, purchase).is_err());

        let h = history(&conn, 50).unwrap();
        assert_eq!(h.len(), 2); // the initial stock isn't there
        assert_eq!((h[0].qty_delta, h[0].undoes), (-10, Some(purchase)));
        assert!(h[1].undone && !h[0].undone);

        // Undoing the undo brings the purchase back.
        assert_eq!(undo(&conn, h[0].id).unwrap().stock_qty, 12);
    }

    #[test]
    fn undo_never_leaves_negative_stock_nor_touches_sales() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 399, 0)).unwrap();
        adjust(&conn, p.id, 5, Reason::Purchase, None).unwrap();
        let purchase = history(&conn, 50).unwrap()[0].id;
        adjust(&conn, p.id, -2, Reason::Loss, None).unwrap();
        assert!(undo(&conn, purchase).is_err());
        assert_eq!(products::get(&conn, p.id).unwrap().stock_qty, 3);

        conn.execute_batch(
            "INSERT INTO sales (id, payment_method, subtotal_cents, total_cents) VALUES (1, 'cash', 1, 1);
             INSERT INTO stock_movements (id, product_id, qty_delta, reason, sale_id) VALUES (99, 1, -1, 'sale', 1);",
        )
        .unwrap();
        assert!(matches!(undo(&conn, 99), Err(Error::NotFound)));
    }

    #[test]
    fn refuses_wrong_sign_zero_and_negative_stock() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 399, 2)).unwrap();
        assert!(adjust(&conn, p.id, 0, Reason::Adjustment, None).is_err());
        assert!(adjust(&conn, p.id, -1, Reason::Purchase, None).is_err());
        assert!(adjust(&conn, p.id, 1, Reason::Loss, None).is_err());
        assert!(adjust(&conn, p.id, -3, Reason::Adjustment, None).is_err());
        assert_eq!(products::get(&conn, p.id).unwrap().stock_qty, 2);
        assert!(matches!(
            adjust(&conn, 999, 1, Reason::Purchase, None),
            Err(Error::NotFound)
        ));
    }
}
