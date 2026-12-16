use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::db::products;
use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Payment {
    Cash,
    Card,
    Transfer,
    Other,
}

impl Payment {
    fn as_str(self) -> &'static str {
        match self {
            Payment::Cash => "cash",
            Payment::Card => "card",
            Payment::Transfer => "transfer",
            Payment::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSaleItem {
    pub product_id: i64,
    pub qty: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSale {
    pub items: Vec<NewSaleItem>,
    pub payment_method: Payment,
    #[serde(default)]
    pub discount_cents: i64,
    pub note: Option<String>,
    /// A unique id the screen gives each sale it sends. The same id again returns the sale already
    /// saved, so a sale sent twice is saved once.
    #[serde(default)]
    pub request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaleItem {
    pub product_id: i64,
    pub title: String,
    pub qty: i64,
    pub unit_price_cents: i64,
    pub line_total_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sale {
    pub id: i64,
    pub status: String,
    pub payment_method: String,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
    pub note: Option<String>,
    pub created_at: String,
    pub items: Vec<SaleItem>,
}

/// Longest `request_id` accepted. A UUID is 36 characters.
const MAX_REQUEST_ID: usize = 64;

/// Record a sale at current prices and take the items out of stock.
/// All or nothing: if any item is short on stock, nothing is saved.
/// A `request_id` already saved returns that sale and changes nothing.
pub fn create(conn: &Connection, s: NewSale) -> Result<Sale> {
    let request_id = s.request_id.as_deref().map(str::trim);
    if request_id.is_some_and(|r| r.is_empty() || r.len() > MAX_REQUEST_ID) {
        return Err(Error::Invalid(
            "El identificador de la venta no es válido".into(),
        ));
    }
    let tx = conn.unchecked_transaction()?;
    if let Some(r) = request_id {
        let saved: Option<i64> = tx
            .query_row("SELECT id FROM sales WHERE request_id = ?1", [r], |row| {
                row.get(0)
            })
            .optional()?;
        if let Some(id) = saved {
            drop(tx);
            return get(conn, id);
        }
    }
    if s.items.is_empty() {
        return Err(Error::Invalid("La venta no tiene productos".into()));
    }
    let mut lines = Vec::with_capacity(s.items.len());
    for it in &s.items {
        if it.qty <= 0 {
            return Err(Error::Invalid("La cantidad tiene que ser 1 o más".into()));
        }
        let p = products::get(&tx, it.product_id)?;
        // Same product twice in the cart counts together.
        let wanted: i64 = s
            .items
            .iter()
            .filter(|o| o.product_id == it.product_id)
            .map(|o| o.qty)
            .sum();
        if wanted > p.stock_qty {
            return Err(Error::Invalid(format!(
                "\"{}\": solo hay {} en stock",
                p.title, p.stock_qty
            )));
        }
        lines.push((p, it.qty));
    }
    let subtotal: i64 = lines.iter().map(|(p, q)| p.price_cents * q).sum();
    if s.discount_cents < 0 || s.discount_cents > subtotal {
        return Err(Error::Invalid(
            "El descuento tiene que estar entre 0 y el subtotal".into(),
        ));
    }
    tx.execute(
        "INSERT INTO sales (payment_method, subtotal_cents, discount_cents, total_cents, note, request_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            s.payment_method.as_str(),
            subtotal,
            s.discount_cents,
            subtotal - s.discount_cents,
            s.note.as_deref().filter(|n| !n.trim().is_empty()),
            request_id
        ],
    )?;
    let sale_id = tx.last_insert_rowid();
    for (p, qty) in &lines {
        tx.execute(
            "INSERT INTO sale_items (sale_id, product_id, title, qty, unit_price_cents, line_total_cents)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![sale_id, p.id, p.title, qty, p.price_cents, p.price_cents * qty],
        )?;
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id) VALUES (?1, ?2, 'sale', ?3)",
            params![p.id, -qty, sale_id],
        )?;
    }
    tx.commit()?;
    get(conn, sale_id)
}

/// Cancel a sale and put its items back in stock.
pub fn void(conn: &Connection, id: i64) -> Result<Sale> {
    let tx = conn.unchecked_transaction()?;
    let status: Option<String> = tx
        .query_row("SELECT status FROM sales WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    match status.as_deref() {
        None => return Err(Error::NotFound),
        Some("voided") => return Err(Error::Invalid("La venta ya está anulada".into())),
        _ => {}
    }
    tx.execute("UPDATE sales SET status = 'voided' WHERE id = ?1", [id])?;
    tx.execute(
        "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id, note)
         SELECT product_id, qty, 'return', sale_id, 'venta anulada' FROM sale_items WHERE sale_id = ?1",
        [id],
    )?;
    tx.commit()?;
    get(conn, id)
}

pub fn get(conn: &Connection, id: i64) -> Result<Sale> {
    let mut sale = conn
        .query_row(
            "SELECT id, status, payment_method, subtotal_cents, discount_cents, total_cents, note, created_at
               FROM sales WHERE id = ?1",
            [id],
            |r| {
                Ok(Sale {
                    id: r.get(0)?,
                    status: r.get(1)?,
                    payment_method: r.get(2)?,
                    subtotal_cents: r.get(3)?,
                    discount_cents: r.get(4)?,
                    total_cents: r.get(5)?,
                    note: r.get(6)?,
                    created_at: r.get(7)?,
                    items: vec![],
                })
            },
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    let mut stmt = conn.prepare(
        "SELECT product_id, title, qty, unit_price_cents, line_total_cents
           FROM sale_items WHERE sale_id = ?1 ORDER BY id",
    )?;
    sale.items = stmt
        .query_map([id], |r| {
            Ok(SaleItem {
                product_id: r.get(0)?,
                title: r.get(1)?,
                qty: r.get(2)?,
                unit_price_cents: r.get(3)?,
                line_total_cents: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(sale)
}

/// Sales on one local day (YYYY-MM-DD), newest first.
pub fn list_for_day(conn: &Connection, day: &str) -> Result<Vec<Sale>> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM sales WHERE date(created_at, 'localtime') = ?1 ORDER BY id DESC")?
        .query_map([day], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    ids.into_iter().map(|id| get(conn, id)).collect()
}

/// The latest sales of any day, newest first.
pub fn recent(conn: &Connection, limit: u32) -> Result<Vec<Sale>> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM sales ORDER BY id DESC LIMIT ?1")?
        .query_map([limit], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    ids.into_iter().map(|id| get(conn, id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::db::products::{create as create_product, get as get_product, tests::comic};

    fn sale(items: &[(i64, i64)], discount: i64) -> NewSale {
        NewSale {
            items: items
                .iter()
                .map(|&(product_id, qty)| NewSaleItem { product_id, qty })
                .collect(),
            payment_method: Payment::Cash,
            discount_cents: discount,
            note: None,
            request_id: None,
        }
    }

    #[test]
    fn same_request_id_saves_the_sale_once() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        let send = || {
            create(
                &conn,
                NewSale {
                    request_id: Some("7f1c2e0a-0d3b-4b8e-9a51-2f6c1d9e4b10".into()),
                    ..sale(&[(a.id, 2)], 0)
                },
            )
            .unwrap()
        };
        let first = send();
        let again = send();
        assert_eq!(first.id, again.id);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 3);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        // Sales without an id are never merged.
        create(&conn, sale(&[(a.id, 1)], 0)).unwrap();
        create(&conn, sale(&[(a.id, 1)], 0)).unwrap();
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 1);
    }

    #[test]
    fn refuses_a_blank_or_long_request_id() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        for id in ["  ", &"x".repeat(65)] {
            let s = NewSale {
                request_id: Some(id.to_string()),
                ..sale(&[(a.id, 1)], 0)
            };
            assert!(create(&conn, s).is_err());
        }
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 5);
    }

    #[test]
    fn sale_records_totals_and_takes_stock() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        let b = create_product(&conn, &comic("B", "1", 1000, 1)).unwrap();
        let s = create(&conn, sale(&[(a.id, 2), (b.id, 1)], 98)).unwrap();
        assert_eq!(
            (s.subtotal_cents, s.discount_cents, s.total_cents),
            (1998, 98, 1900)
        );
        assert_eq!(s.items.len(), 2);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 3);
        assert_eq!(get_product(&conn, b.id).unwrap().stock_qty, 0);
        let today: String = conn
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(list_for_day(&conn, &today).unwrap().len(), 1);
        assert_eq!(recent(&conn, 50).unwrap()[0].id, s.id);
    }

    #[test]
    fn short_stock_saves_nothing() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        let b = create_product(&conn, &comic("B", "1", 1000, 1)).unwrap();
        assert!(create(&conn, sale(&[(a.id, 1), (b.id, 2)], 0)).is_err());
        // Same product split over two lines still counts together.
        assert!(create(&conn, sale(&[(b.id, 1), (b.id, 1)], 0)).is_err());
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 5);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn rejects_bad_input() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        assert!(create(&conn, sale(&[], 0)).is_err());
        assert!(create(&conn, sale(&[(a.id, 0)], 0)).is_err());
        assert!(create(&conn, sale(&[(a.id, 1)], 500)).is_err());
        assert!(create(&conn, sale(&[(a.id, 1)], -1)).is_err());
    }

    #[test]
    fn void_returns_stock_once() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        let s = create(&conn, sale(&[(a.id, 3)], 0)).unwrap();
        assert_eq!(void(&conn, s.id).unwrap().status, "voided");
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 5);
        assert!(void(&conn, s.id).is_err());
        assert!(matches!(void(&conn, 999), Err(Error::NotFound)));
    }
}
