//! Sales reports (docs/negocio/reports.md). They only read.

use rusqlite::Connection;
use serde::Serialize;

use crate::error::Result;
use crate::outbox;
use crate::sales::Payment;

/// The money of one local calendar month (reports rules 1 and 2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Month {
    /// 1 to 12.
    pub month: u32,
    /// Sales not voided (rule 4).
    pub sales: i64,
    /// Given back this month, whatever the month of its sale.
    pub returned_cents: i64,
    /// The part of `total_cents` paid on the website (sales rule 25).
    pub web_cents: i64,
    pub total_cents: i64,
}

/// The 12 months of `year`, the empty ones too.
pub fn sales_by_month(conn: &Connection, year: i32) -> Result<Vec<Month>> {
    let mut months: Vec<Month> = (1..=12)
        .map(|month| Month {
            month,
            ..Default::default()
        })
        .collect();
    let mut stmt = conn.prepare(
        "SELECT CAST(strftime('%m', at, 'localtime') AS INTEGER) AS month,
                sum(sale), sum(returned), sum(CASE WHEN web THEN cents ELSE 0 END), sum(cents)
           FROM (SELECT coalesce(sold_at, created_at) AS at, status <> 'voided' AS sale, 0 AS returned,
                        payment_method = 'web' AS web,
                        -- What was returned before voiding already came off its own month.
                        CASE status WHEN 'voided'
                             THEN (SELECT coalesce(sum(r.total_cents), 0) FROM sale_returns r
                                    WHERE r.sale_id = sales.id)
                             ELSE total_cents END AS cents
                   FROM sales
                 UNION ALL
                 SELECT created_at, 0, total_cents, payment_method = 'web', -total_cents FROM sale_returns)
          WHERE CAST(strftime('%Y', at, 'localtime') AS INTEGER) = ?1
          GROUP BY month",
    )?;
    let mut rows = stmt.query([year])?;
    while let Some(r) = rows.next()? {
        let m = &mut months[usize::from(r.get::<_, u8>(0)?) - 1];
        m.sales = r.get(1)?;
        m.returned_cents = r.get(2)?;
        m.web_cents = r.get(3)?;
        m.total_cents = r.get(4)?;
    }
    Ok(months)
}

/// The same on a PC in online mode: its copy, plus the sales still in its queue (rule 5).
pub fn sales_by_month_with_queue(conn: &Connection, year: i32) -> Result<Vec<Month>> {
    let mut months = sales_by_month(conn, year)?;
    let mut local = conn.prepare(
        "SELECT CAST(strftime('%Y', ?1, 'localtime') AS INTEGER),
                CAST(strftime('%m', ?1, 'localtime') AS INTEGER)",
    )?;
    for sale in outbox::pending_sales(conn, None)? {
        let (sale_year, month): (i32, u8) =
            local.query_row([&sale.sold_at], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if sale_year != year {
            continue;
        }
        let m = &mut months[usize::from(month) - 1];
        m.sales += 1;
        m.total_cents += sale.total_cents;
        if sale.payment_method == Payment::Web.as_str() {
            m.web_cents += sale.total_cents;
        }
    }
    Ok(months)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchanges::{self, NewExchange, NewExchangeItem};
    use crate::open_in_memory;
    use crate::products::{create as create_product, tests::comic};
    use crate::returns::{self, NewReturn, NewReturnItem};
    use crate::sales::{self, NewSale, NewSaleItem, Payment, Sale};

    /// Sell `qty` units at $ 10 at a local time ("YYYY-MM-DD HH:MM:SS").
    fn sell(conn: &Connection, qty: i64, payment_method: Payment, at: &str) -> Sale {
        let product = create_product(conn, &comic("Saga", "1", 1000, 50)).unwrap();
        let web = payment_method == Payment::Web;
        let sale = sales::create(
            conn,
            NewSale {
                items: vec![NewSaleItem {
                    product_id: product.id,
                    qty,
                    discount_cents: 0,
                }],
                payment_method,
                second_payment: None,
                discount_cents: 0,
                note: None,
                request_id: None,
                paid_day_start: web.then(|| "2026-01-01 03:00:00".into()),
            },
        )
        .unwrap();
        conn.execute(
            "UPDATE sales SET sold_at = datetime(?2, 'utc') WHERE id = ?1",
            (sale.id, at),
        )
        .unwrap();
        sale
    }

    /// Give back `qty` units of a sale at a local time.
    fn give_back(conn: &Connection, sale: &Sale, qty: i64, payment_method: Payment, at: &str) {
        returns::create(
            conn,
            &NewReturn {
                sale_id: sale.id,
                items: vec![NewReturnItem {
                    item_id: sale.items[0].id,
                    qty,
                    damaged: false,
                }],
                payment_method,
            },
        )
        .unwrap();
        conn.execute(
            "UPDATE sale_returns SET created_at = datetime(?1, 'utc')
              WHERE id = (SELECT max(id) FROM sale_returns)",
            [at],
        )
        .unwrap();
    }

    fn month(conn: &Connection, year: i32, month: usize) -> Month {
        sales_by_month(conn, year).unwrap()[month - 1]
    }

    #[test]
    fn a_sale_counts_in_its_local_month_and_year() {
        let conn = open_in_memory().unwrap();
        sell(&conn, 1, Payment::Cash, "2026-10-31 23:59:59");
        sell(&conn, 2, Payment::Card, "2026-11-01 00:00:00");
        sell(&conn, 3, Payment::Cash, "2026-11-30 23:59:59");
        sell(&conn, 4, Payment::Cash, "2025-11-15 12:00:00");
        let nov = Month {
            month: 11,
            sales: 2,
            total_cents: 5000,
            ..Default::default()
        };
        assert_eq!(month(&conn, 2026, 11), nov);
        assert_eq!(month(&conn, 2026, 10).total_cents, 1000);
        assert_eq!(month(&conn, 2025, 11).total_cents, 4000);
        assert_eq!(sales_by_month(&conn, 2026).unwrap().len(), 12);
    }

    #[test]
    fn a_return_comes_off_the_month_it_was_made() {
        let conn = open_in_memory().unwrap();
        let s = sell(&conn, 3, Payment::Cash, "2026-10-20 12:00:00");
        give_back(&conn, &s, 1, Payment::Cash, "2026-11-05 12:00:00");
        assert_eq!(month(&conn, 2026, 10).total_cents, 3000);
        let nov = Month {
            month: 11,
            returned_cents: 1000,
            total_cents: -1000,
            ..Default::default()
        };
        assert_eq!(month(&conn, 2026, 11), nov);
    }

    #[test]
    fn a_voided_sale_leaves_its_month_but_not_what_was_returned_before() {
        let conn = open_in_memory().unwrap();
        let whole = sell(&conn, 2, Payment::Cash, "2026-10-10 12:00:00");
        sales::void(&conn, whole.id).unwrap();
        assert_eq!(month(&conn, 2026, 10).sales, 0);
        assert_eq!(month(&conn, 2026, 10).total_cents, 0);

        // 1 of 3 came back in November, then the sale is voided: nothing is left over both months.
        let part = sell(&conn, 3, Payment::Cash, "2026-10-20 12:00:00");
        give_back(&conn, &part, 1, Payment::Cash, "2026-11-05 12:00:00");
        sales::void(&conn, part.id).unwrap();
        assert_eq!(month(&conn, 2026, 10).sales, 0);
        assert_eq!(month(&conn, 2026, 10).total_cents, 1000);
        assert_eq!(month(&conn, 2026, 11).total_cents, -1000);
    }

    #[test]
    fn web_sales_are_in_the_total_and_apart() {
        let conn = open_in_memory().unwrap();
        sell(&conn, 1, Payment::Cash, "2026-10-10 12:00:00");
        let web = sell(&conn, 3, Payment::Web, "2026-10-10 12:00:00");
        give_back(&conn, &web, 1, Payment::Web, "2026-10-11 12:00:00");
        let oct = Month {
            month: 10,
            sales: 2,
            returned_cents: 1000,
            web_cents: 2000,
            total_cents: 3000,
        };
        assert_eq!(month(&conn, 2026, 10), oct);
    }

    #[test]
    fn an_exchange_counts_on_its_own_day_and_adds_one_sale() {
        let conn = open_in_memory().unwrap();
        let old = sell(&conn, 1, Payment::Cash, "2020-10-10 12:00:00");
        let taken = create_product(&conn, &comic("Akira", "3", 1500, 5)).unwrap();
        // Made now: $ 10 come back, $ 15 are taken, the customer pays $ 5.
        let new = exchanges::create(
            &conn,
            &NewExchange {
                new_return: NewReturn {
                    sale_id: old.id,
                    items: vec![NewReturnItem {
                        item_id: old.items[0].id,
                        qty: 1,
                        damaged: false,
                    }],
                    payment_method: Payment::Cash,
                },
                items: vec![NewExchangeItem {
                    product_id: taken.id,
                    qty: 1,
                }],
                payment_method: Some(Payment::Cash),
                difference_cents: 500,
                request_id: "3f2b8c1e-5d4a-4c6b-9e7f-0a1b2c3d4e5f".into(),
            },
        )
        .unwrap();
        let at: String = conn
            .query_row("SELECT datetime(?1, 'localtime')", [&new.sold_at], |r| {
                r.get(0)
            })
            .unwrap();
        let (year, m): (i32, u32) = (at[..4].parse().unwrap(), at[5..7].parse().unwrap());
        let expected = Month {
            month: m,
            sales: 1,
            returned_cents: 1000,
            web_cents: 0,
            total_cents: 500,
        };
        assert_eq!(month(&conn, year, m as usize), expected);
        assert_eq!(month(&conn, 2020, 10).total_cents, 1000);
    }

    #[test]
    fn on_a_pc_in_online_mode_the_queue_counts_too() {
        let conn = open_in_memory().unwrap();
        sell(&conn, 1, Payment::Cash, "2026-10-10 12:00:00");
        let product = create_product(&conn, &comic("Taza", "2", 1000, 50)).unwrap();
        let sale = NewSale {
            items: vec![NewSaleItem {
                product_id: product.id,
                qty: 2,
                discount_cents: 0,
            }],
            payment_method: Payment::Web,
            second_payment: None,
            discount_cents: 0,
            note: None,
            request_id: Some("3f2b8c1e-5d4a-4c6b-9e7f-0a1b2c3d4e5f".into()),
            paid_day_start: Some("2026-01-01 03:00:00".into()),
        };
        let queued = outbox::queue_sale(&conn, sale, false).unwrap();
        let at: String = conn
            .query_row("SELECT datetime(?1, 'localtime')", [&queued.sold_at], |r| {
                r.get(0)
            })
            .unwrap();
        let (year, month): (i32, usize) = (at[..4].parse().unwrap(), at[5..7].parse().unwrap());
        let before = sales_by_month(&conn, year).unwrap()[month - 1];
        let with_queue = sales_by_month_with_queue(&conn, year).unwrap()[month - 1];
        assert_eq!(with_queue.sales, before.sales + 1);
        assert_eq!(with_queue.web_cents, before.web_cents + 2000);
        assert_eq!(with_queue.total_cents, before.total_cents + 2000);
        // Another year doesn't take it.
        assert_eq!(
            sales_by_month_with_queue(&conn, year - 1).unwrap(),
            sales_by_month(&conn, year - 1).unwrap()
        );
    }
}
