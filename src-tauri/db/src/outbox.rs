//! The PC's queue of sales in online mode (sales rules 14 to 16 and 27, plan in `docs/arquitectura-2-pcs.md`).
//!
//! A sale is checked here, against the PC's copy less what the queue already took, and waits in
//! `local_outbox` until the server confirms it. A confirmed sale stays 30 days, marked `sent`: if the server
//! is lost, a new one gets them again. A sale the server can't save is a `problem`: it is set aside, never
//! deleted, and the rest of the queue goes on.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::products;
use crate::sales::{self, NewSale, Sale, SaleItem, SentSale, SentSaleItem};

/// What the screen shows when the copy says there isn't enough (sales rule 14). The clerk confirms and the
/// sale goes again with `allow_short`.
pub const SHORT_STOCK: &str = "El sistema dice que no hay stock. ¿Vender igual?";

/// Days a confirmed sale stays in the queue, for a server rebuilt from a PC's copy.
pub const KEEP_SENT_DAYS: i64 = 30;

/// Entries the copy doesn't have yet: waiting, set aside, or confirmed but not downloaded.
/// A sale the copy already has is never counted again, whatever the queue says: the server may have saved it
/// before its answer got lost.
const NOT_IN_COPY: &str = "NOT EXISTS (SELECT 1 FROM sales s WHERE s.request_id = o.request_id)";

/// Check a sale against the copy and put it in the queue. It takes the copy's titles and prices (rule 4).
/// The same `request_id` again returns the sale already queued or saved.
pub fn queue_sale(conn: &Connection, s: NewSale, allow_short: bool) -> Result<Sale> {
    let request_id = s
        .request_id
        .as_deref()
        .map(|r| r.trim().to_ascii_lowercase())
        .ok_or_else(|| Error::Invalid("La venta no tiene identificador".into()))?;
    if let Some(sale) = find(conn, &request_id)? {
        return Ok(sale);
    }
    let tx = conn.unchecked_transaction()?;
    let now: String = tx.query_row("SELECT datetime('now')", [], |r| r.get(0))?;
    sales::check_methods(s.payment_method, s.second_payment)?;
    // A preorder picked up takes the price of its payment day from the copy (sales rule 25).
    let paid = sales::paid_day(&tx, &s)?;
    let mut items = Vec::with_capacity(s.items.len());
    for it in &s.items {
        let p = products::get(&tx, it.product_id).map_err(|e| match e {
            // Rule 1: only products in the catalog.
            Error::NotFound => Error::Invalid("Ese producto no está en el catálogo".into()),
            e => e,
        })?;
        let unit_price_cents = sales::counter_price(&tx, &p, paid.as_deref())?;
        items.push(SentSaleItem {
            product_id: p.id,
            title: p.title,
            qty: it.qty,
            unit_price_cents,
            discount_cents: it.discount_cents,
            kind: Some(p.kind),
        });
    }
    let sent = SentSale {
        request_id: request_id.clone(),
        sold_at: now.clone(),
        sent_at: now,
        items,
        payment_method: s.payment_method,
        second_payment: s.second_payment,
        discount_cents: s.discount_cents,
        note: s.note.filter(|n| !n.trim().is_empty()),
    };
    sales::check_sent(&sent)?;
    if !allow_short {
        let taken = queued_qty(&tx)?;
        for it in &sent.items {
            let wanted: i64 = sent
                .items
                .iter()
                .filter(|o| o.product_id == it.product_id)
                .map(|o| o.qty)
                .sum();
            let stock = products::get(&tx, it.product_id)?.stock_qty;
            if wanted > stock - taken.get(&it.product_id).copied().unwrap_or(0) {
                return Err(Error::Invalid(SHORT_STOCK.into()));
            }
        }
    }
    tx.execute(
        "INSERT INTO local_outbox (request_id, payload, sold_at) VALUES (?1, ?2, ?3)",
        params![request_id, to_text(&sent)?, sent.sold_at],
    )?;
    tx.commit()?;
    Ok(as_sale(&sent))
}

/// The sale with this id, from the copy or the queue.
fn find(conn: &Connection, request_id: &str) -> Result<Option<Sale>> {
    let saved: Option<i64> = conn
        .query_row(
            "SELECT id FROM sales WHERE request_id = ?1",
            [request_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = saved {
        return sales::get(conn, id).map(Some);
    }
    let queued: Option<String> = conn
        .query_row(
            "SELECT payload FROM local_outbox WHERE request_id = ?1",
            [request_id],
            |r| r.get(0),
        )
        .optional()?;
    queued
        .map(|p| from_text(&p).map(|s| as_sale(&s)))
        .transpose()
}

/// Units each product has in sales the copy doesn't have yet.
pub fn queued_qty(conn: &Connection) -> Result<HashMap<i64, i64>> {
    let mut taken = HashMap::new();
    for s in not_in_copy(conn, None)? {
        for it in s.items {
            *taken.entry(it.product_id).or_insert(0) += it.qty;
        }
    }
    Ok(taken)
}

/// Take the queue's units off every product in a read's result (sales rule 14): any object with an `id`
/// and a `stock_qty` is a product.
pub fn subtract_queued(conn: &Connection, value: &mut Value) -> Result<()> {
    let taken = queued_qty(conn)?;
    if !taken.is_empty() {
        walk(value, &taken);
    }
    Ok(())
}

fn walk(value: &mut Value, taken: &HashMap<i64, i64>) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|v| walk(v, taken)),
        Value::Object(map) => {
            let id = map.get("id").and_then(Value::as_i64);
            if let (Some(id), Some(Value::Number(n))) = (id, map.get_mut("stock_qty"))
                && let (Some(q), Some(t)) = (n.as_i64(), taken.get(&id))
            {
                *n = (q - t).into();
            }
            map.values_mut().for_each(|v| walk(v, taken));
        }
        _ => {}
    }
}

/// Sales the copy doesn't have yet, as the screen shows them ("Por enviar"), newest first. `day`: only
/// those made that local day (YYYY-MM-DD).
pub fn pending_sales(conn: &Connection, day: Option<&str>) -> Result<Vec<Sale>> {
    Ok(not_in_copy(conn, day)?.iter().map(as_sale).collect())
}

/// A line of a sale the copy doesn't have yet, for the reports.
pub struct PendingLine {
    pub sold_at: String,
    pub product_id: i64,
    pub qty: i64,
    /// Less its own discount and its share of the sale's.
    pub cents: i64,
}

pub fn pending_lines(conn: &Connection) -> Result<Vec<PendingLine>> {
    let mut lines = vec![];
    for s in not_in_copy(conn, None)? {
        let (_, shares) = sales::check_sent(&s)?;
        for (it, share) in s.items.iter().zip(shares) {
            lines.push(PendingLine {
                sold_at: s.sold_at.clone(),
                product_id: it.product_id,
                qty: it.qty,
                cents: it.unit_price_cents * it.qty - it.discount_cents - share,
            });
        }
    }
    Ok(lines)
}

fn not_in_copy(conn: &Connection, day: Option<&str>) -> Result<Vec<SentSale>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT payload FROM local_outbox o
          WHERE {NOT_IN_COPY} AND (?1 IS NULL OR date(o.sold_at, 'localtime') = ?1)
          ORDER BY o.id DESC"
    ))?;
    let payloads: Vec<String> = stmt
        .query_map([day], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    payloads.iter().map(|p| from_text(p)).collect()
}

/// The next sale to send, oldest first.
pub fn next_pending(conn: &Connection) -> Result<Option<(i64, SentSale)>> {
    let row: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, payload FROM local_outbox WHERE status = 'pending' ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    row.map(|(id, p)| from_text(&p).map(|s| (id, s)))
        .transpose()
}

pub fn mark_sent(conn: &Connection, id: i64, sale_id: i64) -> Result<()> {
    conn.execute(
        "UPDATE local_outbox SET status = 'sent', sale_id = ?2, problem = NULL, sent_at = datetime('now')
          WHERE id = ?1",
        params![id, sale_id],
    )?;
    Ok(())
}

pub fn mark_problem(conn: &Connection, id: i64, problem: &str) -> Result<()> {
    conn.execute(
        "UPDATE local_outbox SET status = 'problem', problem = ?2 WHERE id = ?1",
        params![id, problem],
    )?;
    Ok(())
}

/// Send a sale set aside again, after it was fixed by hand (sales rule 27).
pub fn retry(conn: &Connection, id: i64) -> Result<()> {
    match conn.execute(
        "UPDATE local_outbox SET status = 'pending' WHERE id = ?1 AND status = 'problem'",
        [id],
    )? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

/// A new server, rebuilt from a PC's copy, gets this PC's confirmed sales of the last 30 days again. The
/// `request_id` keeps it from saving one twice.
pub fn resend_recent(conn: &Connection) -> Result<usize> {
    Ok(conn.execute(
        "UPDATE local_outbox SET status = 'pending', sale_id = NULL
          WHERE status = 'sent' AND sent_at >= datetime('now', ?1)",
        [format!("-{KEEP_SENT_DAYS} days")],
    )?)
}

/// Confirmed sales leave the queue, when the PC goes online with a server's copy that doesn't have them.
pub fn forget_sent(conn: &Connection) -> Result<usize> {
    Ok(conn.execute("DELETE FROM local_outbox WHERE status = 'sent'", [])?)
}

/// Confirmed sales older than 30 days leave the queue.
pub fn forget_old(conn: &Connection) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM local_outbox WHERE status = 'sent' AND sent_at < datetime('now', ?1)",
        [format!("-{KEEP_SENT_DAYS} days")],
    )?)
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Counts {
    /// Waiting to be sent.
    pub pending: i64,
    /// Set aside: the server couldn't save them.
    pub problems: i64,
}

pub fn counts(conn: &Connection) -> Result<Counts> {
    Ok(conn.query_row(
        "SELECT count(*) FILTER (WHERE status = 'pending'), count(*) FILTER (WHERE status = 'problem')
           FROM local_outbox",
        [],
        |r| {
            Ok(Counts {
                pending: r.get(0)?,
                problems: r.get(1)?,
            })
        },
    )?)
}

/// A sale the server couldn't save, for the list "Ventas con problema".
#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    /// Its place in the queue, to send it again. Not a sale number: it has none yet.
    pub queue_id: i64,
    pub problem: String,
    #[serde(flatten)]
    pub sale: Sale,
}

pub fn problems(conn: &Connection) -> Result<Vec<Problem>> {
    let mut stmt = conn.prepare(
        "SELECT id, coalesce(problem, ''), payload FROM local_outbox WHERE status = 'problem' ORDER BY id",
    )?;
    let rows: Vec<(i64, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(id, problem, p)| {
            Ok(Problem {
                queue_id: id,
                problem,
                sale: as_sale(&from_text(&p)?),
            })
        })
        .collect()
}

/// A queued sale as the screens show a sale. It has no number until the server saves it.
fn as_sale(s: &SentSale) -> Sale {
    let items: Vec<SaleItem> = s
        .items
        .iter()
        .map(|it| SaleItem {
            id: 0,
            returned_qty: 0,
            product_id: it.product_id,
            title: it.title.clone(),
            qty: it.qty,
            unit_price_cents: it.unit_price_cents,
            discount_cents: it.discount_cents,
            line_total_cents: it.unit_price_cents * it.qty - it.discount_cents,
        })
        .collect();
    let subtotal: i64 = items.iter().map(|i| i.line_total_cents).sum();
    Sale {
        id: 0,
        status: "completed".into(),
        payment_method: s.payment_method.as_str().into(),
        second_payment: s.second_payment,
        subtotal_cents: subtotal,
        discount_cents: s.discount_cents,
        total_cents: subtotal - s.discount_cents,
        returned_cents: 0,
        exchange_of: None,
        note: s.note.clone(),
        sold_at: s.sold_at.clone(),
        created_at: s.sold_at.clone(),
        items,
        pending: true,
    }
}

fn to_text(s: &SentSale) -> Result<String> {
    serde_json::to_string(s).map_err(|e| Error::Invalid(e.to_string()))
}

fn from_text(p: &str) -> Result<SentSale> {
    serde_json::from_str(p).map_err(|e| Error::Invalid(format!("Venta de la cola ilegible: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;
    use crate::products::{create, tests::comic};
    use crate::sales::{NewSaleItem, Payment, SecondPayment};
    use serde_json::json;

    const R1: &str = "7f1c2e0a-0d3b-4b8e-9a51-2f6c1d9e4b10";
    const R2: &str = "0b6a1f3e-52c4-4d7a-8e90-c13f5a2d7e64";

    fn sale(request_id: &str, items: &[(i64, i64)]) -> NewSale {
        NewSale {
            items: items
                .iter()
                .map(|&(product_id, qty)| NewSaleItem {
                    product_id,
                    qty,
                    discount_cents: 0,
                })
                .collect(),
            payment_method: Payment::Cash,
            second_payment: None,
            discount_cents: 0,
            note: None,
            request_id: Some(request_id.into()),
            paid_day_start: None,
        }
    }

    fn outbox_rows(conn: &Connection) -> i64 {
        conn.query_row("SELECT count(*) FROM local_outbox", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn a_queued_sale_takes_the_copys_prices_and_changes_no_shop_table() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 2)).unwrap();
        let s = queue_sale(&conn, sale(R1, &[(a.id, 1)]), false).unwrap();
        assert!(s.pending);
        assert_eq!((s.id, s.total_cents), (0, 1500));
        assert_eq!(s.items[0].title, "Saga");
        // The copy is the server's: the sale only waits in the queue.
        assert_eq!(products::get(&conn, a.id).unwrap().stock_qty, 2);
        let n: i64 = conn
            .query_row("SELECT count(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        // F12 twice: the same sale, queued once. Upper case is the same id.
        queue_sale(&conn, sale(&R1.to_uppercase(), &[(a.id, 1)]), false).unwrap();
        assert_eq!(outbox_rows(&conn), 1);
        assert_eq!(counts(&conn).unwrap().pending, 1);
    }

    #[test]
    fn a_queued_preorder_pickup_takes_the_payment_days_price_from_the_copy() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 2)).unwrap();
        conn.execute(
            "INSERT INTO price_changes (product_id, old_price_cents, new_price_cents, created_at)
             VALUES (?1, 1200, 1500, '2026-12-10 23:00:00')",
            [a.id],
        )
        .unwrap();
        let pickup = NewSale {
            payment_method: Payment::Web,
            paid_day_start: Some("2026-12-10 03:00:00".into()),
            ..sale(R1, &[(a.id, 1)])
        };
        let s = queue_sale(&conn, pickup, false).unwrap();
        assert_eq!((s.payment_method.as_str(), s.total_cents), ("web", 1200));
        // Without its day it is refused at the counter, before the queue.
        let no_day = NewSale {
            payment_method: Payment::Web,
            ..sale(R2, &[(a.id, 1)])
        };
        assert!(queue_sale(&conn, no_day, false).is_err());
        assert_eq!(outbox_rows(&conn), 1);
    }

    #[test]
    fn stock_is_the_copy_less_the_queue() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 2)).unwrap();
        queue_sale(&conn, sale(R1, &[(a.id, 2)]), false).unwrap();
        let mut found =
            crate::handle::handle(&conn, "search_products", json!({ "query": "saga" })).unwrap();
        subtract_queued(&conn, &mut found).unwrap();
        assert_eq!(found["items"][0]["stock_qty"], 0);

        // Short by the copy less the queue: the clerk is asked (rule 14).
        let err = queue_sale(&conn, sale(R2, &[(a.id, 1)]), false).unwrap_err();
        assert_eq!(err.to_string(), SHORT_STOCK);
        assert_eq!(outbox_rows(&conn), 1);
        // Confirmed: it goes into the queue anyway.
        queue_sale(&conn, sale(R2, &[(a.id, 1)]), true).unwrap();
        assert_eq!(queued_qty(&conn).unwrap()[&a.id], 3);
    }

    #[test]
    fn refuses_what_the_server_would_refuse() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 2)).unwrap();
        assert!(queue_sale(&conn, sale(R1, &[(999, 1)]), true).is_err()); // not in the catalog
        assert!(queue_sale(&conn, sale(R1, &[(a.id, 0)]), true).is_err());
        assert!(queue_sale(&conn, sale("x", &[(a.id, 1)]), true).is_err());
        let s = NewSale {
            discount_cents: 2000,
            ..sale(R1, &[(a.id, 1)])
        };
        assert!(queue_sale(&conn, s, true).is_err());
        assert_eq!(outbox_rows(&conn), 0);
    }

    #[test]
    fn a_queued_sale_keeps_its_line_discount_and_the_cap_on_books() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 2)).unwrap();
        let with = |discount_cents| {
            let mut s = sale(R1, &[(a.id, 1)]);
            s.items[0].discount_cents = discount_cents;
            queue_sale(&conn, s, false)
        };
        assert!(with(151).is_err());
        assert_eq!(outbox_rows(&conn), 0);
        let s = with(150).unwrap();
        assert_eq!((s.items[0].discount_cents, s.total_cents), (150, 1350));
        let (_, queued) = next_pending(&conn).unwrap().unwrap();
        assert_eq!(sales::record_sent(&conn, queued).unwrap().total_cents, 1350);
    }

    #[test]
    fn a_sale_paid_with_other_never_enters_the_queue() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 2)).unwrap();
        let mut s = sale(R1, &[(a.id, 1)]);
        s.payment_method = Payment::Other;
        assert!(queue_sale(&conn, s, false).is_err());
        assert_eq!(outbox_rows(&conn), 0);
    }

    #[test]
    fn a_queued_sale_keeps_its_two_payment_methods() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 2)).unwrap();
        let with = |cents| {
            let second_payment = Some(SecondPayment {
                method: Payment::Card,
                cents,
            });
            let s = NewSale {
                second_payment,
                ..sale(R1, &[(a.id, 1)])
            };
            (queue_sale(&conn, s, false), second_payment)
        };
        assert!(with(1500).0.is_err());
        assert_eq!(outbox_rows(&conn), 0);
        let (queued, second) = with(500);
        assert_eq!(queued.unwrap().second_payment, second);
        let (_, sent) = next_pending(&conn).unwrap().unwrap();
        assert_eq!(
            sales::record_sent(&conn, sent).unwrap().second_payment,
            second
        );
    }

    #[test]
    fn the_queue_goes_in_order_and_sets_problems_aside() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 1500, 5)).unwrap();
        queue_sale(&conn, sale(R1, &[(a.id, 1)]), false).unwrap();
        queue_sale(&conn, sale(R2, &[(a.id, 1)]), false).unwrap();
        let (first, s) = next_pending(&conn).unwrap().unwrap();
        assert_eq!(s.request_id, R1);
        mark_problem(
            &conn,
            first,
            "La venta tiene un producto que no está en el catálogo (#1)",
        )
        .unwrap();
        let (second, s) = next_pending(&conn).unwrap().unwrap();
        assert_eq!(s.request_id, R2);
        mark_sent(&conn, second, 77).unwrap();
        assert!(next_pending(&conn).unwrap().is_none());
        let c = counts(&conn).unwrap();
        assert_eq!((c.pending, c.problems), (0, 1));
        let p = problems(&conn).unwrap();
        assert_eq!(p.len(), 1);
        assert!(p[0].problem.contains("catálogo"));
        // Both still count as taken: one set aside, one not downloaded yet.
        assert_eq!(queued_qty(&conn).unwrap()[&a.id], 2);
        let today: String = conn
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(pending_sales(&conn, Some(&today)).unwrap().len(), 2);
        assert!(pending_sales(&conn, Some("2000-01-01")).unwrap().is_empty());

        retry(&conn, first).unwrap();
        assert_eq!(next_pending(&conn).unwrap().unwrap().0, first);
        assert!(matches!(retry(&conn, second), Err(Error::NotFound)));

        // A new server gets confirmed sales again; old ones leave the queue.
        assert_eq!(resend_recent(&conn).unwrap(), 1);
        mark_sent(&conn, second, 78).unwrap();
        conn.execute(
            "UPDATE local_outbox SET sent_at = datetime('now', '-31 days') WHERE id = ?1",
            [second],
        )
        .unwrap();
        assert_eq!(forget_old(&conn).unwrap(), 1);
        assert_eq!(outbox_rows(&conn), 1);
    }
}
