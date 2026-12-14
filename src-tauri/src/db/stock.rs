use rusqlite::{Connection, params};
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
