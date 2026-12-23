//! Returning part of a sale (sales rules 12, 13, 22 and 23). The sale never changes: each return is its own
//! record, and it counts on the day it was made.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::sales::{self, Payment, Sale};

#[derive(Debug, Clone, Deserialize)]
pub struct NewReturnItem {
    /// The line of the sale (`SaleItem::id`).
    pub item_id: i64,
    pub qty: i64,
    /// It came back damaged: the money goes back, but it can't be sold again (rule 29).
    #[serde(default)]
    pub damaged: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewReturn {
    pub sale_id: i64,
    pub items: Vec<NewReturnItem>,
    /// How the money goes back: a method the sale was paid with (rule 13).
    pub payment_method: Payment,
}

/// A line of a return, worked out.
struct Line {
    item_id: i64,
    product_id: i64,
    qty: i64,
    amount_cents: i64,
    damaged: bool,
}

/// The discount of the first `n` units of a line: the same cents each, and the cents left over one by one to
/// the first units, so all the units add up to `discount` exactly (rule 23).
fn discount_of(discount: i64, qty: i64, n: i64) -> i64 {
    n * (discount / qty) + n.min(discount % qty)
}

/// Check a return and work out what each line gives back: its price less its own discount and its share of the
/// sale discount (rule 22).
fn work_out(conn: &Connection, r: &NewReturn) -> Result<Vec<Line>> {
    let sale = sales::get(conn, r.sale_id)?;
    if sale.status == "voided" {
        return Err(Error::Invalid(
            "La venta está anulada: ya se devolvió todo".into(),
        ));
    }
    let method = r.payment_method;
    if method.as_str() != sale.payment_method
        && sale.second_payment.is_none_or(|s| s.method != method)
    {
        return Err(Error::Invalid(
            "La plata vuelve por un medio con el que se pagó la venta".into(),
        ));
    }
    if r.items.is_empty() {
        return Err(Error::Invalid(
            "Elegir al menos un producto para devolver".into(),
        ));
    }
    let totals: Vec<i64> = sale.items.iter().map(|i| i.line_total_cents).collect();
    let shares = sales::shares(sale.discount_cents, &totals);
    let mut lines: Vec<Line> = Vec::with_capacity(r.items.len());
    for it in &r.items {
        let found = sale
            .items
            .iter()
            .zip(&shares)
            .find(|(i, _)| i.id == it.item_id);
        let Some((item, share)) = found else {
            return Err(Error::Invalid("Ese producto no es de esta venta".into()));
        };
        if it.qty <= 0 || lines.iter().any(|l| l.item_id == it.item_id) {
            return Err(Error::Invalid("La cantidad tiene que ser 1 o más".into()));
        }
        let left = item.qty - item.returned_qty;
        if it.qty > left {
            return Err(Error::Invalid(format!(
                "\"{}\": quedan {left} para devolver",
                item.title
            )));
        }
        let discount = item.discount_cents + share;
        let before = item.returned_qty;
        let off = discount_of(discount, item.qty, before + it.qty)
            - discount_of(discount, item.qty, before);
        lines.push(Line {
            item_id: item.id,
            product_id: item.product_id,
            qty: it.qty,
            amount_cents: item.unit_price_cents * it.qty - off,
            damaged: it.damaged,
        });
    }
    Ok(lines)
}

#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub total_cents: i64,
}

/// The money a return would give back, without saving anything.
pub fn preview(conn: &Connection, r: &NewReturn) -> Result<Preview> {
    let total_cents = work_out(conn, r)?.iter().map(|l| l.amount_cents).sum();
    Ok(Preview { total_cents })
}

/// Save a return and put its units back in stock, all or nothing. Damaged units leave it again as a loss.
/// Returns the sale as it is now.
pub fn create(conn: &Connection, r: &NewReturn) -> Result<Sale> {
    let tx = conn.unchecked_transaction()?;
    insert(&tx, r)?;
    tx.commit()?;
    sales::get(conn, r.sale_id)
}

/// `create` without its own transaction, for an exchange. Returns the return's id and its money.
pub(crate) fn insert(tx: &Connection, r: &NewReturn) -> Result<(i64, i64)> {
    let lines = work_out(tx, r)?;
    let total: i64 = lines.iter().map(|l| l.amount_cents).sum();
    tx.execute(
        "INSERT INTO sale_returns (sale_id, payment_method, total_cents) VALUES (?1, ?2, ?3)",
        params![r.sale_id, r.payment_method.as_str(), total],
    )?;
    let return_id = tx.last_insert_rowid();
    for l in &lines {
        tx.execute(
            "INSERT INTO sale_return_items (return_id, sale_item_id, qty, amount_cents) VALUES (?1, ?2, ?3, ?4)",
            params![return_id, l.item_id, l.qty, l.amount_cents],
        )?;
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id, note)
             VALUES (?1, ?2, 'return', ?3, 'devolución de un producto')",
            params![l.product_id, l.qty, r.sale_id],
        )?;
        if l.damaged {
            // Without `sale_id`, like a loss typed by hand, so Historial shows it and can undo it (rule 29).
            tx.execute(
                "INSERT INTO stock_movements (product_id, qty_delta, reason, note)
                 VALUES (?1, ?2, 'loss', ?3)",
                params![
                    l.product_id,
                    -l.qty,
                    format!("Devuelto dañado, venta #{}", r.sale_id)
                ],
            )?;
        }
    }
    Ok((return_id, total))
}

#[derive(Debug, Clone, Serialize)]
pub struct ReturnItem {
    pub title: String,
    pub qty: i64,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Return {
    pub id: i64,
    pub sale_id: i64,
    pub payment_method: String,
    pub total_cents: i64,
    pub created_at: String,
    pub items: Vec<ReturnItem>,
}

/// Returns made on one local day (YYYY-MM-DD), newest first, whatever the day of their sale (rule 12).
pub fn list_for_day(conn: &Connection, day: &str) -> Result<Vec<Return>> {
    let mut list: Vec<Return> = conn
        .prepare(
            "SELECT id, sale_id, payment_method, total_cents, created_at FROM sale_returns
              WHERE date(created_at, 'localtime') = ?1 ORDER BY created_at DESC, id DESC",
        )?
        .query_map([day], |r| {
            Ok(Return {
                id: r.get(0)?,
                sale_id: r.get(1)?,
                payment_method: r.get(2)?,
                total_cents: r.get(3)?,
                created_at: r.get(4)?,
                items: vec![],
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT i.title, r.qty, r.amount_cents
           FROM sale_return_items r JOIN sale_items i ON i.id = r.sale_item_id
          WHERE r.return_id = ?1 ORDER BY r.id",
    )?;
    for r in &mut list {
        r.items = stmt
            .query_map([r.id], |row| {
                Ok(ReturnItem {
                    title: row.get(0)?,
                    qty: row.get(1)?,
                    amount_cents: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;
    use crate::products::{create as create_product, get as get_product, tests::comic};
    use crate::sales::{NewSale, NewSaleItem, SecondPayment};

    fn product(conn: &Connection, title: &str, price: i64) -> i64 {
        create_product(conn, &comic(title, "1", price, 10))
            .unwrap()
            .id
    }

    fn sell(conn: &Connection, items: &[(i64, i64)], discount_cents: i64) -> Sale {
        let items = items
            .iter()
            .map(|&(product_id, qty)| NewSaleItem {
                product_id,
                qty,
                discount_cents: 0,
            })
            .collect();
        sales::create(
            conn,
            NewSale {
                items,
                payment_method: Payment::Cash,
                second_payment: None,
                discount_cents,
                note: None,
                request_id: None,
                paid_day_start: None,
            },
        )
        .unwrap()
    }

    /// Give back `qty` units of the sale's line number `line`, in cash.
    fn back(sale: &Sale, line: usize, qty: i64) -> NewReturn {
        NewReturn {
            sale_id: sale.id,
            items: vec![NewReturnItem {
                item_id: sale.items[line].id,
                qty,
                damaged: false,
            }],
            payment_method: Payment::Cash,
        }
    }

    fn stock(conn: &Connection, id: i64) -> i64 {
        get_product(conn, id).unwrap().stock_qty
    }

    #[test]
    fn a_return_gives_back_only_its_units_and_their_money() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 3000));
        // 10 % off 5000: 200 from A's line, 300 from B's.
        let s = sell(&conn, &[(a, 2), (b, 1)], 500);
        assert_eq!(preview(&conn, &back(&s, 0, 1)).unwrap().total_cents, 900);
        assert_eq!(stock(&conn, a), 8); // a preview saves nothing
        let s = create(&conn, &back(&s, 0, 1)).unwrap();
        assert_eq!((stock(&conn, a), stock(&conn, b)), (9, 9));
        assert_eq!((s.status.as_str(), s.total_cents), ("completed", 4500));
        assert_eq!((s.items[0].returned_qty, s.returned_cents), (1, 900));
        let m = crate::stock::movements(&conn, a, 1).unwrap();
        assert_eq!((m[0].reason.as_str(), m[0].sale_id), ("return", Some(s.id)));
    }

    #[test]
    fn a_damaged_unit_gives_the_money_back_but_leaves_the_stock_as_a_loss() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 3000));
        let s = sell(&conn, &[(a, 2), (b, 1)], 0);
        let mut r = back(&s, 0, 2);
        r.items[0].damaged = true;
        r.items.push(back(&s, 1, 1).items[0].clone());
        let s = create(&conn, &r).unwrap();
        assert_eq!(s.returned_cents, 5000);
        // Only the good one can be sold again.
        assert_eq!((stock(&conn, a), stock(&conn, b)), (8, 10));
        let moves = crate::stock::movements(&conn, a, 2).unwrap();
        let got: Vec<_> = moves
            .iter()
            .map(|m| (m.reason.as_str(), m.qty_delta))
            .collect();
        assert_eq!(got, [("loss", -2), ("return", 2)]);
        assert_eq!(
            moves[0].note.as_deref(),
            Some(format!("Devuelto dañado, venta #{}", s.id).as_str())
        );

        // It was fine after all: undoing the loss puts it back in stock, once, and the money doesn't change.
        let history = crate::stock::history(&conn, 10).unwrap();
        assert_eq!(history.len(), 1);
        crate::stock::undo(&conn, history[0].id).unwrap();
        assert_eq!(stock(&conn, a), 10);
        assert!(crate::stock::undo(&conn, history[0].id).is_err());
        assert_eq!(sales::get(&conn, s.id).unwrap().returned_cents, 5000);
    }

    #[test]
    fn voiding_after_a_damaged_return_gives_back_only_the_rest() {
        let conn = open_in_memory().unwrap();
        let a = product(&conn, "A", 1000);
        let s = sell(&conn, &[(a, 3)], 0);
        let mut r = back(&s, 0, 1);
        r.items[0].damaged = true;
        create(&conn, &r).unwrap();
        sales::void(&conn, s.id).unwrap();
        assert_eq!(stock(&conn, a), 9);
    }

    #[test]
    fn units_returned_one_by_one_add_up_to_what_was_paid() {
        let conn = open_in_memory().unwrap();
        let a = product(&conn, "A", 1000);
        // 100 off 3 units: 34, 33 and 33.
        let mut s = sell(&conn, &[(a, 3)], 100);
        let mut paid_back = vec![];
        for _ in 0..3 {
            let before = s.returned_cents;
            s = create(&conn, &back(&s, 0, 1)).unwrap();
            paid_back.push(s.returned_cents - before);
        }
        assert_eq!(paid_back, [966, 967, 967]);
        assert_eq!(s.returned_cents, s.total_cents);
    }

    #[test]
    fn a_line_discount_comes_off_what_goes_back() {
        let conn = open_in_memory().unwrap();
        let a = product(&conn, "A", 1000);
        let s = sales::create(
            &conn,
            NewSale {
                items: vec![NewSaleItem {
                    product_id: a,
                    qty: 2,
                    discount_cents: 200,
                }],
                payment_method: Payment::Cash,
                second_payment: None,
                discount_cents: 0,
                note: None,
                request_id: None,
                paid_day_start: None,
            },
        )
        .unwrap();
        assert_eq!(preview(&conn, &back(&s, 0, 1)).unwrap().total_cents, 900);
    }

    #[test]
    fn never_more_than_was_sold_and_never_half_saved() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 1000));
        let s = sell(&conn, &[(a, 2), (b, 1)], 0);
        let other = sell(&conn, &[(a, 1)], 0);
        create(&conn, &back(&s, 0, 1)).unwrap();
        let mut twice = back(&s, 0, 1);
        twice.items.push(twice.items[0].clone());
        let mut one_bad = back(&s, 1, 1);
        one_bad.items.push(NewReturnItem {
            item_id: s.items[0].id,
            qty: 2,
            damaged: false,
        });
        let mut foreign = back(&s, 0, 1);
        foreign.items[0].item_id = other.items[0].id;
        let mut empty = back(&s, 0, 1);
        empty.items.clear();
        for bad in [
            back(&s, 0, 2),
            back(&s, 0, 0),
            twice,
            one_bad,
            foreign,
            empty,
        ] {
            assert!(create(&conn, &bad).is_err(), "{bad:?}");
        }
        assert_eq!((stock(&conn, a), stock(&conn, b)), (8, 9));
        assert_eq!(sales::get(&conn, s.id).unwrap().returned_cents, 1000);
    }

    #[test]
    fn the_money_goes_back_by_a_method_of_the_sale() {
        let conn = open_in_memory().unwrap();
        let a = product(&conn, "A", 1000);
        let s = sell(&conn, &[(a, 1)], 0);
        let by = |s: &Sale, payment_method| NewReturn {
            payment_method,
            ..back(s, 0, 1)
        };
        assert!(create(&conn, &by(&s, Payment::Card)).is_err());
        let two = sales::create(
            &conn,
            NewSale {
                items: vec![NewSaleItem {
                    product_id: a,
                    qty: 2,
                    discount_cents: 0,
                }],
                payment_method: Payment::Cash,
                second_payment: Some(SecondPayment {
                    method: Payment::Card,
                    cents: 300,
                }),
                discount_cents: 0,
                note: None,
                request_id: None,
                paid_day_start: None,
            },
        )
        .unwrap();
        assert!(create(&conn, &by(&two, Payment::Transfer)).is_err());
        // All of it by one of the two, even past what that one paid.
        create(&conn, &by(&two, Payment::Card)).unwrap();
        create(&conn, &by(&two, Payment::Cash)).unwrap();
    }

    #[test]
    fn voiding_after_a_return_gives_back_only_what_is_still_out() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 1000));
        let s = sell(&conn, &[(a, 3), (b, 1)], 0);
        create(&conn, &back(&s, 0, 1)).unwrap();
        create(&conn, &back(&s, 1, 1)).unwrap();
        let s = sales::void(&conn, s.id).unwrap();
        assert_eq!((s.status.as_str(), s.returned_cents), ("voided", 2000));
        assert_eq!((stock(&conn, a), stock(&conn, b)), (10, 10));
        assert!(create(&conn, &back(&s, 0, 1)).is_err());
    }

    #[test]
    fn a_sale_returned_whole_cant_be_voided_or_returned_again() {
        let conn = open_in_memory().unwrap();
        let a = product(&conn, "A", 1000);
        let s = sell(&conn, &[(a, 2)], 0);
        let s = create(&conn, &back(&s, 0, 2)).unwrap();
        assert_eq!(s.status, "completed");
        assert!(sales::void(&conn, s.id).is_err());
        assert!(create(&conn, &back(&s, 0, 1)).is_err());
        assert_eq!(stock(&conn, a), 10);
    }

    #[test]
    fn a_return_counts_on_the_day_it_was_made() {
        let conn = open_in_memory().unwrap();
        let a = product(&conn, "A", 1000);
        let s = sell(&conn, &[(a, 1)], 0);
        conn.execute("UPDATE sales SET sold_at = '2026-12-10 15:00:00'", [])
            .unwrap();
        create(&conn, &back(&s, 0, 1)).unwrap();
        let today: String = conn
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
            .unwrap();
        let list = list_for_day(&conn, &today).unwrap();
        assert_eq!(
            (list.len(), list[0].sale_id, list[0].total_cents),
            (1, s.id, 1000)
        );
        assert_eq!(
            (list[0].items[0].title.as_str(), list[0].items[0].qty),
            ("A", 1)
        );
        assert!(list_for_day(&conn, "2026-12-10").unwrap().is_empty());
    }
}
