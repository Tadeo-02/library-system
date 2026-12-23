//! Exchanging products of a sale for others (sales rules 31 to 34): a return and a new sale, saved together.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;

use crate::error::{Error, Result};
use crate::products;
use crate::returns::{self, NewReturn};
use crate::sales::{self, NewSale, NewSaleItem, Payment, Sale, SecondPayment};

#[derive(Debug, Clone, Deserialize)]
pub struct NewExchangeItem {
    pub product_id: i64,
    pub qty: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewExchange {
    /// What the customer brings back. Its method is the one that money was paid with (rule 13).
    pub new_return: NewReturn,
    /// What the customer takes, at today's prices.
    pub items: Vec<NewExchangeItem>,
    /// How the customer pays the difference. Needed only when the new products cost more.
    pub payment_method: Option<Payment>,
    /// The difference the screen showed: above 0 the customer pays it, below 0 it goes back. The exchange is
    /// refused if it isn't that any more, e.g. another PC changed a price.
    pub difference_cents: i64,
    /// Like a sale's: the same id again returns the exchange already saved.
    pub request_id: String,
}

/// The screen loads the prices again after any refusal.
const PRICE_CHANGED: &str = "Cambió un precio. Revisar la diferencia y volver a tocar Cambiar";

/// How the new sale is paid (rule 32): the method of what came back covers its part, and the customer pays the
/// rest. When the new products cost less, the return already gives the difference back by that same method.
fn payment(
    credit: i64,
    credit_method: Payment,
    total: i64,
    rest_method: Option<Payment>,
) -> Result<(Payment, Option<SecondPayment>)> {
    if total <= credit {
        return Ok((credit_method, None));
    }
    let rest = rest_method.ok_or_else(|| {
        Error::Invalid("Lo nuevo cuesta más: elegir cómo paga la diferencia el cliente".into())
    })?;
    if rest == Payment::Web {
        return Err(Error::Invalid(
            "La diferencia se paga en efectivo, con tarjeta o por transferencia".into(),
        ));
    }
    if credit == 0 || rest == credit_method {
        return Ok((rest, None));
    }
    Ok((
        credit_method,
        Some(SecondPayment {
            method: rest,
            cents: total - credit,
        }),
    ))
}

/// Save an exchange, all or nothing. Returns the new sale.
pub fn create(conn: &Connection, e: &NewExchange) -> Result<Sale> {
    let request_id = sales::checked_request_id(Some(&e.request_id))?;
    let tx = conn.unchecked_transaction()?;
    let saved: Option<i64> = tx
        .query_row(
            "SELECT id FROM sales WHERE request_id = ?1",
            [request_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = saved {
        drop(tx);
        return sales::get(conn, id);
    }
    let credit_method = e.new_return.payment_method;
    let old = sales::get(&tx, e.new_return.sale_id)?;
    let not_here = |m: &str| m == Payment::Web.as_str() || m == Payment::Other.as_str();
    if not_here(&old.payment_method)
        || old
            .second_payment
            .is_some_and(|p| not_here(p.method.as_str()))
    {
        return Err(Error::Invalid(
            "Lo pagado con Web u Otro no se cambia acá: hacer la devolución y después una venta"
                .into(),
        ));
    }
    if e.items.is_empty() {
        return Err(Error::Invalid(
            "Elegir al menos un producto para llevar".into(),
        ));
    }
    // First the return, so what came back can also be what the customer takes.
    let (return_id, credit) = returns::insert(&tx, &e.new_return)?;
    let mut total: i64 = 0;
    for it in &e.items {
        let price = products::get(&tx, it.product_id)?.price_cents;
        total = price
            .checked_mul(it.qty)
            .and_then(|line| total.checked_add(line))
            .ok_or_else(|| Error::Invalid("La venta es demasiado grande".into()))?;
    }
    if total - credit != e.difference_cents {
        return Err(Error::Invalid(PRICE_CHANGED.into()));
    }
    let (payment_method, second_payment) = payment(credit, credit_method, total, e.payment_method)?;
    let sale_id = sales::insert(
        &tx,
        &NewSale {
            items: e
                .items
                .iter()
                .map(|it| NewSaleItem {
                    product_id: it.product_id,
                    qty: it.qty,
                    discount_cents: 0,
                })
                .collect(),
            payment_method,
            second_payment,
            discount_cents: 0,
            note: None,
            request_id: Some(e.request_id.clone()),
            paid_day_start: None,
        },
    )?;
    tx.execute(
        "UPDATE sales SET exchange_return_id = ?2 WHERE id = ?1",
        params![sale_id, return_id],
    )?;
    tx.commit()?;
    sales::get(conn, sale_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_in_memory;
    use crate::products::{create as create_product, get as get_product, tests::comic};
    use crate::returns::NewReturnItem;

    fn product(conn: &Connection, title: &str, price: i64) -> i64 {
        create_product(conn, &comic(title, "1", price, 5))
            .unwrap()
            .id
    }

    /// Sell one unit of `product_id`, less `discount`.
    fn sell(conn: &Connection, product_id: i64, method: Payment, discount: i64) -> Sale {
        sales::create(
            conn,
            NewSale {
                items: vec![NewSaleItem {
                    product_id,
                    qty: 1,
                    discount_cents: discount,
                }],
                payment_method: method,
                second_payment: None,
                discount_cents: 0,
                note: None,
                request_id: None,
                paid_day_start: None,
            },
        )
        .unwrap()
    }

    /// Exchange the first line of `sale` for one unit of `product_id`.
    fn swap(
        conn: &Connection,
        sale: &Sale,
        method: Payment,
        product_id: i64,
        rest: Option<Payment>,
    ) -> NewExchange {
        let price = get_product(conn, product_id).unwrap().price_cents;
        NewExchange {
            difference_cents: price - sale.items[0].line_total_cents,
            new_return: NewReturn {
                sale_id: sale.id,
                items: vec![NewReturnItem {
                    item_id: sale.items[0].id,
                    qty: 1,
                    damaged: false,
                }],
                payment_method: method,
            },
            items: vec![NewExchangeItem { product_id, qty: 1 }],
            payment_method: rest,
            request_id: format!("exchange-{}", sale.id),
        }
    }

    fn stock(conn: &Connection, id: i64) -> i64 {
        get_product(conn, id).unwrap().stock_qty
    }

    #[test]
    fn a_dearer_product_is_paid_with_what_came_back_and_the_difference() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 3000));
        // What came back is worth what the customer paid: 900, not 1000.
        let old = sell(&conn, a, Payment::Card, 100);
        let new = create(
            &conn,
            &swap(&conn, &old, Payment::Card, b, Some(Payment::Cash)),
        )
        .unwrap();
        assert_eq!(
            (new.total_cents, new.payment_method.as_str()),
            (3000, "card")
        );
        let rest = new.second_payment.unwrap();
        assert_eq!((rest.method, rest.cents), (Payment::Cash, 2100));
        assert_eq!(new.exchange_of, Some(old.id));
        assert_eq!((stock(&conn, a), stock(&conn, b)), (5, 4));
        let old = sales::get(&conn, old.id).unwrap();
        assert_eq!((old.returned_cents, old.exchange_of), (900, None));

        // By the same method, it is one payment.
        let old = sell(&conn, a, Payment::Cash, 0);
        let new = create(
            &conn,
            &swap(&conn, &old, Payment::Cash, b, Some(Payment::Cash)),
        )
        .unwrap();
        assert_eq!(
            (new.payment_method.as_str(), new.second_payment),
            ("cash", None)
        );
    }

    #[test]
    fn a_cheaper_product_gives_the_difference_back_by_the_methods_of_the_sale() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 3000));
        let old = sell(&conn, b, Payment::Card, 0);
        let new = create(&conn, &swap(&conn, &old, Payment::Card, a, None)).unwrap();
        assert_eq!(
            (new.payment_method.as_str(), new.second_payment),
            ("card", None)
        );
        // 3000 back and 1000 in, both by card: 2000 back.
        let back = sales::get(&conn, old.id).unwrap().returned_cents;
        assert_eq!(back - new.total_cents, 2000);
    }

    #[test]
    fn a_damaged_unit_is_swapped_for_another_of_the_same() {
        let conn = open_in_memory().unwrap();
        let a = product(&conn, "A", 1000);
        let old = sell(&conn, a, Payment::Cash, 0);
        let mut e = swap(&conn, &old, Payment::Cash, a, None);
        e.new_return.items[0].damaged = true;
        create(&conn, &e).unwrap();
        assert_eq!(stock(&conn, a), 3); // one sold and lost, one with the customer
    }

    #[test]
    fn an_exchange_is_all_or_nothing_and_saved_once() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 3000));
        let old = sell(&conn, a, Payment::Cash, 0);
        let good = swap(&conn, &old, Payment::Cash, b, Some(Payment::Cash));

        let mut unpaid = good.clone();
        unpaid.payment_method = None;
        let mut too_many = good.clone();
        too_many.items[0].qty = 6;
        too_many.difference_cents = 6 * 3000 - 1000;
        let mut none = good.clone();
        none.items[0].qty = 0;
        none.difference_cents = -1000;
        let mut empty = good.clone();
        empty.items.clear();
        let mut other = good.clone();
        other.payment_method = Some(Payment::Other);
        let mut web = good.clone();
        web.payment_method = Some(Payment::Web);
        for bad in [unpaid, too_many, none, empty, other, web] {
            assert!(create(&conn, &bad).is_err(), "{bad:?}");
        }
        // Another PC changed the price since the screen showed the difference.
        let mut stale = good.clone();
        stale.difference_cents -= 300;
        let error = create(&conn, &stale).unwrap_err().to_string();
        assert_eq!(error, PRICE_CHANGED);
        assert_eq!((stock(&conn, a), stock(&conn, b)), (4, 5));
        assert_eq!(sales::get(&conn, old.id).unwrap().returned_cents, 0);

        let first = create(&conn, &good).unwrap();
        assert_eq!(create(&conn, &good).unwrap().id, first.id);
        assert_eq!((stock(&conn, a), stock(&conn, b)), (5, 4));

        // Voiding the new sale leaves the return as it is.
        sales::void(&conn, first.id).unwrap();
        assert_eq!((stock(&conn, a), stock(&conn, b)), (5, 5));
        assert_eq!(sales::get(&conn, old.id).unwrap().returned_cents, 1000);
    }

    #[test]
    fn a_sale_paid_on_the_website_is_not_exchanged_here() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 1000));
        let old = sell(&conn, a, Payment::Cash, 0);
        conn.execute("UPDATE sales SET payment_method = 'web'", [])
            .unwrap();
        let error = create(&conn, &swap(&conn, &old, Payment::Web, b, None))
            .unwrap_err()
            .to_string();
        assert!(error.contains("hacer la devolución"), "{error}");
        // Nor one paid in part with the old "Otro" (rule 34), whatever the method picked.
        conn.execute(
            "UPDATE sales SET payment_method = 'cash', second_payment_method = 'other',
                              second_payment_cents = 900",
            [],
        )
        .unwrap();
        assert!(create(&conn, &swap(&conn, &old, Payment::Cash, b, None)).is_err());
        assert_eq!(stock(&conn, a), 4);
    }
}
