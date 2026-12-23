//! Sales reports (docs/negocio/reports.md). They only read.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::outbox;
use crate::products::{self, Kind, Product};
use crate::sales::{self, Payment};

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

/// How many products the list of best sellers shows (rule 7).
const BEST_SELLERS: usize = 50;

/// What to list the best sellers of (rules 8 and 14).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BestSellersOf {
    pub year: i32,
    /// 1 to 12. `None`: the whole year.
    pub month: Option<u32>,
    /// `None`: every kind.
    pub kind: Option<Kind>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BestSeller {
    /// As it is now, with its stock.
    pub product: Product,
    /// Units sold, less the ones returned.
    pub qty: i64,
    /// What was charged for them, less every discount and what was given back (rule 11).
    pub total_cents: i64,
}

/// Units and money of each product.
type Totals = HashMap<i64, (i64, i64)>;

fn add(totals: &mut Totals, product_id: i64, qty: i64, cents: i64) {
    let t = totals.entry(product_id).or_default();
    t.0 += qty;
    t.1 += cents;
}

/// The products with the most units sold in a period (rules 7 to 14).
pub fn best_sellers(conn: &Connection, of: BestSellersOf) -> Result<Vec<BestSeller>> {
    ranked(conn, of.kind, sold(conn, of)?)
}

/// The same on a PC in online mode: its copy, plus the sales still in its queue (rule 15).
pub fn best_sellers_with_queue(conn: &Connection, of: BestSellersOf) -> Result<Vec<BestSeller>> {
    let mut totals = sold(conn, of)?;
    let (format, value) = period(of);
    let mut in_period = conn.prepare("SELECT strftime(?1, ?2, 'localtime') = ?3")?;
    for line in outbox::pending_lines(conn)? {
        if in_period.query_row((format, &line.sold_at, &value), |r| r.get(0))? {
            add(&mut totals, line.product_id, line.qty, line.cents);
        }
    }
    ranked(conn, of.kind, totals)
}

/// `strftime` format and value that a local time in the period has.
fn period(of: BestSellersOf) -> (&'static str, String) {
    match of.month {
        Some(month) => ("%Y-%m", format!("{:04}-{month:02}", of.year)),
        None => ("%Y", format!("{:04}", of.year)),
    }
}

/// Everything sold in the period, less what was given back in it (rules 10 and 11).
fn sold(conn: &Connection, of: BestSellersOf) -> Result<Totals> {
    let (format, value) = period(of);
    let mut totals = Totals::new();
    // Of a voided sale only what was returned before counts: that already came off its own month.
    let mut stmt = conn.prepare(
        "SELECT s.id, i.id, i.product_id, i.qty, i.line_total_cents,
                CASE WHEN s.discount_cents = 0 THEN 0 ELSE i.sale_discount_share_cents END
           FROM sales s JOIN sale_items i ON i.sale_id = s.id
          WHERE s.status <> 'voided'
            AND strftime(?1, coalesce(s.sold_at, s.created_at), 'localtime') = ?2",
    )?;
    let mut rows = stmt.query((format, &value))?;
    // Shares of sales from before they were saved, by line.
    let mut old_shares: HashMap<i64, i64> = HashMap::new();
    while let Some(r) = rows.next()? {
        let (sale_id, line_id): (i64, i64) = (r.get(0)?, r.get(1)?);
        let share = match r.get::<_, Option<i64>>(5)? {
            Some(share) => share,
            None => {
                if !old_shares.contains_key(&line_id) {
                    let sale = sales::get(conn, sale_id)?;
                    let shares = sales::sale_shares(conn, &sale)?;
                    old_shares.extend(sale.items.iter().map(|i| i.id).zip(shares));
                }
                old_shares.get(&line_id).copied().unwrap_or(0)
            }
        };
        let line_total: i64 = r.get(4)?;
        add(&mut totals, r.get(2)?, r.get(3)?, line_total - share);
    }
    let mut stmt = conn.prepare(
        "SELECT i.product_id, sum(sign * ri.qty), sum(sign * ri.amount_cents)
           FROM (SELECT r.id, -1 AS sign FROM sale_returns r
                  WHERE strftime(?1, r.created_at, 'localtime') = ?2
                 UNION ALL
                 SELECT r.id, 1 FROM sale_returns r JOIN sales s ON s.id = r.sale_id
                  WHERE s.status = 'voided'
                    AND strftime(?1, coalesce(s.sold_at, s.created_at), 'localtime') = ?2) returned
           JOIN sale_return_items ri ON ri.return_id = returned.id
           JOIN sale_items i ON i.id = ri.sale_item_id
          GROUP BY i.product_id",
    )?;
    let mut rows = stmt.query((format, &value))?;
    while let Some(r) = rows.next()? {
        add(&mut totals, r.get(0)?, r.get(1)?, r.get(2)?);
    }
    Ok(totals)
}

/// The first ones of a kind, by units and then by money.
fn ranked(conn: &Connection, kind: Option<Kind>, totals: Totals) -> Result<Vec<BestSeller>> {
    let of_kind: HashSet<i64> = conn
        .prepare("SELECT id FROM products WHERE ?1 IS NULL OR kind = ?1")?
        .query_map([kind.map(Kind::as_str)], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut list: Vec<(i64, i64, i64)> = totals
        .into_iter()
        .filter(|(id, (qty, _))| *qty > 0 && of_kind.contains(id))
        .map(|(id, (qty, cents))| (id, qty, cents))
        .collect();
    // The id last, so a full tie always comes out in the same order.
    list.sort_by_key(|&(id, qty, cents)| (Reverse(qty), Reverse(cents), id));
    list.into_iter()
        .take(BEST_SELLERS)
        .map(|(id, qty, total_cents)| {
            Ok(BestSeller {
                product: products::get(conn, id)?,
                qty,
                total_cents,
            })
        })
        .collect()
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
            discount_cents: 100,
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
        assert_eq!(with_queue.web_cents, before.web_cents + 1900);
        assert_eq!(with_queue.total_cents, before.total_cents + 1900);
        let of = BestSellersOf {
            year,
            month: Some(month as u32),
            kind: None,
        };
        let queued = best_sellers_with_queue(&conn, of).unwrap();
        let line = queued.iter().find(|b| b.product.id == product.id).unwrap();
        assert_eq!((line.qty, line.total_cents), (2, 1900));
        // Another year doesn't take it.
        assert_eq!(
            sales_by_month_with_queue(&conn, year - 1).unwrap(),
            sales_by_month(&conn, year - 1).unwrap()
        );
    }

    fn product(conn: &Connection, title: &str, price: i64) -> i64 {
        create_product(conn, &comic(title, "1", price, 100))
            .unwrap()
            .id
    }

    /// Sell several products, `(product, units)`, at a local time.
    fn sell_all(conn: &Connection, items: &[(i64, i64)], discount_cents: i64, at: &str) -> Sale {
        let items = items
            .iter()
            .map(|&(product_id, qty)| NewSaleItem {
                product_id,
                qty,
                discount_cents: 0,
            })
            .collect();
        let sale = sales::create(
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
        .unwrap();
        conn.execute(
            "UPDATE sales SET sold_at = datetime(?2, 'utc') WHERE id = ?1",
            (sale.id, at),
        )
        .unwrap();
        sale
    }

    /// `(product, units, money)` of the best sellers.
    fn best(conn: &Connection, year: i32, month: Option<u32>) -> Vec<(i64, i64, i64)> {
        let of = BestSellersOf {
            year,
            month,
            kind: None,
        };
        best_sellers(conn, of)
            .unwrap()
            .iter()
            .map(|b| (b.product.id, b.qty, b.total_cents))
            .collect()
    }

    #[test]
    fn best_sellers_go_by_units_then_by_money_in_a_month_or_a_year() {
        let conn = open_in_memory().unwrap();
        let (a, b, c) = (
            product(&conn, "A", 1000),
            product(&conn, "B", 3000),
            product(&conn, "C", 2000),
        );
        sell_all(&conn, &[(a, 2), (b, 1), (c, 2)], 0, "2026-10-31 23:59:59");
        sell_all(&conn, &[(b, 4)], 0, "2026-11-01 00:00:00");
        sell_all(&conn, &[(a, 9)], 0, "2025-10-10 12:00:00");
        assert_eq!(
            best(&conn, 2026, Some(10)),
            [(c, 2, 4000), (a, 2, 2000), (b, 1, 3000)]
        );
        assert_eq!(
            best(&conn, 2026, None),
            [(b, 5, 15000), (c, 2, 4000), (a, 2, 2000)]
        );
    }

    #[test]
    fn best_sellers_take_returns_and_voided_sales_off_as_the_months_do() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 3000));
        // 3 sold in October, 1 back in November, then voided: October keeps the one that came back.
        let voided = sell_all(&conn, &[(a, 3)], 0, "2026-10-10 12:00:00");
        give_back(&conn, &voided, 1, Payment::Cash, "2026-11-05 12:00:00");
        sales::void(&conn, voided.id).unwrap();
        assert_eq!(best(&conn, 2026, Some(10)), [(a, 1, 1000)]);
        // 0 units or less doesn't show, in the month or over the year.
        assert_eq!(best(&conn, 2026, Some(11)), []);
        assert_eq!(best(&conn, 2026, None), []);

        let kept = sell_all(&conn, &[(b, 5)], 0, "2026-11-10 12:00:00");
        give_back(&conn, &kept, 2, Payment::Cash, "2026-11-12 12:00:00");
        assert_eq!(best(&conn, 2026, Some(11)), [(b, 3, 9000)]);
    }

    #[test]
    fn the_money_of_the_products_is_what_was_charged() {
        let conn = open_in_memory().unwrap();
        let (a, b) = (product(&conn, "A", 1000), product(&conn, "B", 3000));
        // 5 % off 5000: 100 from A's line, 150 from B's.
        let s = sell_all(&conn, &[(a, 2), (b, 1)], 250, "2026-10-10 12:00:00");
        let expected = [(a, 2, 1900), (b, 1, 2850)];
        assert_eq!(best(&conn, 2026, Some(10)), expected);
        assert_eq!(month(&conn, 2026, 10).total_cents, 4750);
        // A sale from before the shares were saved.
        conn.execute("UPDATE sale_items SET sale_discount_share_cents = NULL", [])
            .unwrap();
        assert_eq!(best(&conn, 2026, Some(10)), expected);
        give_back(&conn, &s, 1, Payment::Cash, "2026-10-11 12:00:00");
        assert_eq!(best(&conn, 2026, Some(10)), [(b, 1, 2850), (a, 1, 950)]);
    }

    #[test]
    fn best_sellers_are_50_at_most_within_the_kind_picked() {
        let conn = open_in_memory().unwrap();
        for n in 0..51 {
            let id = product(&conn, &format!("Cómic {n}"), 1000);
            sell_all(&conn, &[(id, 2)], 0, "2026-10-10 12:00:00");
        }
        let mut novel = comic("Novela", "1", 1000, 5);
        novel.fields.kind = Kind::Book;
        let book = create_product(&conn, &novel).unwrap().id;
        sell_all(&conn, &[(book, 1)], 0, "2026-10-10 12:00:00");
        products::set_active(&conn, book, false).unwrap();
        assert_eq!(best(&conn, 2026, Some(10)).len(), 50);
        // Inactive now, but it was sold.
        let of = BestSellersOf {
            year: 2026,
            month: Some(10),
            kind: Some(Kind::Book),
        };
        let books = best_sellers(&conn, of).unwrap();
        assert_eq!(books.len(), 1);
        assert_eq!(
            (books[0].product.id, books[0].product.active),
            (book, false)
        );
    }
}
