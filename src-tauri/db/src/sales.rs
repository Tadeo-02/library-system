use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::products::{self, Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Payment {
    Cash,
    Card,
    Transfer,
    /// Only in old sales: new ones can't take it (rule 28).
    Other,
    /// A preorder paid on the shop's website, sold when the customer picks it up (rules 24 and 25). Not money
    /// in the drawer.
    Web,
}

impl Payment {
    pub fn as_str(self) -> &'static str {
        match self {
            Payment::Cash => "cash",
            Payment::Card => "card",
            Payment::Transfer => "transfer",
            Payment::Other => "other",
            Payment::Web => "web",
        }
    }

    fn parse(s: &str) -> Result<Self> {
        match s {
            "cash" => Ok(Payment::Cash),
            "card" => Ok(Payment::Card),
            "transfer" => Ok(Payment::Transfer),
            "other" => Ok(Payment::Other),
            "web" => Ok(Payment::Web),
            _ => Err(Error::Invalid(format!("Medio de pago desconocido: {s}"))),
        }
    }
}

/// The second method of a sale paid with two (rule 10). The first one paid the rest of the total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecondPayment {
    pub method: Payment,
    pub cents: i64,
}

/// "Otro" doesn't say how a sale was paid: new sales can't take it (rule 28). A sale already in a PC's queue is
/// not checked: it happened.
pub(crate) fn check_methods(first: Payment, second: Option<SecondPayment>) -> Result<()> {
    if first == Payment::Other || second.is_some_and(|s| s.method == Payment::Other) {
        return Err(Error::Invalid(
            "\"Otro\" ya no se usa. Elegir efectivo, tarjeta o transferencia".into(),
        ));
    }
    Ok(())
}

/// Two methods, not the same one twice, and each pays a part of the total (rule 10).
fn check_second(first: Payment, second: Option<SecondPayment>, total: i64) -> Result<()> {
    let Some(second) = second else {
        return Ok(());
    };
    if first == Payment::Web || second.method == Payment::Web {
        return Err(Error::Invalid(
            "Un retiro de preventa se paga solo con Web (ya pagado): no se divide el pago".into(),
        ));
    }
    if second.method == first {
        return Err(Error::Invalid(
            "Los dos medios de pago tienen que ser distintos".into(),
        ));
    }
    if second.cents <= 0 || second.cents >= total {
        return Err(Error::Invalid(
            "Cada medio de pago tiene que cubrir una parte del total. Revisar los montos.".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSaleItem {
    pub product_id: i64,
    pub qty: i64,
    /// Off the whole line, not per unit (rule 9).
    #[serde(default)]
    pub discount_cents: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSale {
    pub items: Vec<NewSaleItem>,
    pub payment_method: Payment,
    #[serde(default)]
    pub second_payment: Option<SecondPayment>,
    #[serde(default)]
    pub discount_cents: i64,
    pub note: Option<String>,
    /// A unique id the screen gives each sale it sends. The same id again returns the sale already
    /// saved, so a sale sent twice is saved once.
    #[serde(default)]
    pub request_id: Option<String>,
    /// Only for a preorder picked up (rules 24 and 25), paid with `web`: when the day the customer paid on the
    /// website started, in UTC (`YYYY-MM-DD HH:MM:SS`). Each line takes the price of that day.
    #[serde(default)]
    pub paid_day_start: Option<String>,
}

/// For a counter sale: `None`, or for a preorder picked up, when the day it was paid on the website started
/// (rule 24). Checks that `web` and the payment day go together, and that the day has started (rule 25).
pub(crate) fn paid_day(conn: &Connection, s: &NewSale) -> Result<Option<String>> {
    match (s.payment_method, s.paid_day_start.as_deref()) {
        (Payment::Web, Some(day)) => {
            late_sold_at(conn, day)?;
            Ok(Some(day.to_string()))
        }
        (Payment::Web, None) => Err(Error::Invalid(
            "Elegir el día en que el cliente pagó en la web".into(),
        )),
        (_, Some(_)) => Err(Error::Invalid(
            "El día del pago es solo para un retiro de preventa, pagado con Web (ya pagado)".into(),
        )),
        (_, None) => Ok(None),
    }
}

/// The price a line of a counter sale takes: today's, or the payment day's for a preorder picked up (rule 24).
pub(crate) fn counter_price(
    conn: &Connection,
    p: &products::Product,
    paid_day: Option<&str>,
) -> Result<i64> {
    match paid_day {
        Some(day) => price_at(conn, p.id, day),
        None => Ok(p.price_cents),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SaleItem {
    /// The line's own number, to return it. 0 while the sale is in the queue.
    pub id: i64,
    pub product_id: i64,
    pub title: String,
    pub qty: i64,
    /// Units that came back (rule 12).
    pub returned_qty: i64,
    pub unit_price_cents: i64,
    /// The line's own discount (rule 9).
    pub discount_cents: i64,
    /// Already less `discount_cents`.
    pub line_total_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sale {
    pub id: i64,
    pub status: String,
    /// With a second payment, this one paid the rest of the total.
    pub payment_method: String,
    pub second_payment: Option<SecondPayment>,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
    /// Money given back in returns (rule 12). `total_cents` doesn't change.
    pub returned_cents: i64,
    pub note: Option<String>,
    /// When the sale really happened. It counts on this day (rule 8, and rule 26 for offline sales).
    pub sold_at: String,
    /// When it was saved here. Later than `sold_at` for a sale made offline.
    pub created_at: String,
    pub items: Vec<SaleItem>,
    /// The sale whose products were exchanged for these ones (rule 31).
    pub exchange_of: Option<i64>,
    /// Still in this PC's queue, not on the server yet ("Por enviar"). It has no number: `id` is 0.
    pub pending: bool,
}

/// A line as `check_money` needs it.
struct Line<'a> {
    title: &'a str,
    /// `None`: a sale queued before the cap existed. It already happened, so the cap is not checked.
    kind: Option<Kind>,
    qty: i64,
    unit_price_cents: i64,
    discount_cents: i64,
}

/// Check the amounts of a sale: each line's discount (rule 9), the sale's discount (rule 5) and the 10 % cap on
/// books and comics (prices rule 9). Returns the subtotal and each line's part of the sale's discount.
fn check_money(lines: &[Line], sale_discount: i64) -> Result<(i64, Vec<i64>)> {
    let too_big = || Error::Invalid("La venta es demasiado grande".into());
    let mut subtotal: i64 = 0;
    let mut totals = Vec::with_capacity(lines.len());
    for l in lines {
        let full = l.unit_price_cents.checked_mul(l.qty).ok_or_else(too_big)?;
        if l.discount_cents < 0 || l.discount_cents > full {
            return Err(Error::Invalid(format!(
                "\"{}\": el descuento tiene que estar entre 0 y el total del producto",
                l.title
            )));
        }
        subtotal = subtotal
            .checked_add(full - l.discount_cents)
            .ok_or_else(too_big)?;
        totals.push(full - l.discount_cents);
    }
    if sale_discount < 0 || sale_discount > subtotal {
        return Err(Error::Invalid(
            "El descuento tiene que estar entre 0 y el subtotal".into(),
        ));
    }
    let rooms: Vec<i64> = lines
        .iter()
        .zip(&totals)
        .map(|(l, &total)| room(l.kind, l.unit_price_cents * l.qty, l.discount_cents, total))
        .collect();
    let parts = shares(sale_discount, &totals, &rooms);
    for ((l, share), room) in lines.iter().zip(&parts).zip(&rooms) {
        if matches!(l.kind, Some(Kind::Book | Kind::Comic)) && share > room {
            return Err(Error::Invalid(format!(
                "\"{}\": por ley, un libro o cómic lleva hasta 10 % de descuento, contando su parte del \
                 descuento de la venta. Bajar el descuento.",
                l.title
            )));
        }
    }
    Ok((subtotal, parts))
}

/// How much of the sale discount a line can take: a book or comic, what its own discount leaves of the 10 % cap
/// (prices rule 9); anything else, its whole total.
fn room(kind: Option<Kind>, full: i64, own_discount: i64, total: i64) -> i64 {
    match kind {
        Some(Kind::Book | Kind::Comic) => full / 10 - own_discount,
        _ => total,
    }
}

/// Each line's part of the sale discount (rules 22 and 23): in proportion to its total, rounded down to the
/// cent. The cents left over go one by one to the largest lines that have room for them. `discount` is at most
/// the sum of `totals`. If no line has room, they go to the largest ones anyway, so the parts always add up, and
/// `check_money` refuses the sale.
fn shares(discount: i64, totals: &[i64], rooms: &[i64]) -> Vec<i64> {
    let subtotal: i128 = totals.iter().map(|&t| i128::from(t)).sum();
    if subtotal == 0 {
        return vec![0; totals.len()];
    }
    let mut parts: Vec<i64> = totals
        .iter()
        // At most `t`, so it fits.
        .map(|&t| (i128::from(discount) * i128::from(t) / subtotal) as i64)
        .collect();
    // Fewer than there are lines.
    let mut left = discount - parts.iter().sum::<i64>();
    let mut largest: Vec<usize> = (0..totals.len()).collect();
    largest.sort_by_key(|&i| std::cmp::Reverse(totals[i]));
    while left > 0 {
        let any_room = parts.iter().zip(rooms).any(|(p, r)| p < r);
        for &i in &largest {
            if left > 0 && (!any_room || parts[i] < rooms[i]) {
                parts[i] += 1;
                left -= 1;
            }
        }
    }
    parts
}

/// Each line's part of a saved sale's discount, as it was when it was sold.
pub(crate) fn sale_shares(conn: &Connection, sale: &Sale) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT sale_discount_share_cents FROM sale_items WHERE sale_id = ?1 ORDER BY id",
    )?;
    let saved: Option<Vec<i64>> = stmt
        .query_map([sale.id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // A sale from before the parts were saved: shared without looking at the room, as it was then.
    Ok(saved.unwrap_or_else(|| {
        let totals: Vec<i64> = sale.items.iter().map(|i| i.line_total_cents).collect();
        shares(sale.discount_cents, &totals, &vec![i64::MAX; totals.len()])
    }))
}

/// Longest `request_id` accepted. A UUID is 36 characters.
const MAX_REQUEST_ID: usize = 64;

pub(crate) fn checked_request_id(id: Option<&str>) -> Result<Option<&str>> {
    let id = id.map(str::trim);
    if id.is_some_and(|r| r.is_empty() || r.len() > MAX_REQUEST_ID) {
        return Err(Error::Invalid(
            "El identificador de la venta no es válido".into(),
        ));
    }
    Ok(id)
}

/// Record a sale at current prices and take the items out of stock.
/// All or nothing: if any item is short on stock, nothing is saved.
/// A `request_id` already saved returns that sale and changes nothing.
pub fn create(conn: &Connection, s: NewSale) -> Result<Sale> {
    let request_id = checked_request_id(s.request_id.as_deref())?;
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
    let id = insert(&tx, &s)?;
    tx.commit()?;
    get(conn, id)
}

/// `create` without its own transaction, for an exchange. Returns the sale's id.
pub(crate) fn insert(tx: &Connection, s: &NewSale) -> Result<i64> {
    let request_id = checked_request_id(s.request_id.as_deref())?;
    if s.items.is_empty() {
        return Err(Error::Invalid("La venta no tiene productos".into()));
    }
    check_methods(s.payment_method, s.second_payment)?;
    let paid = paid_day(tx, s)?;
    let mut lines = Vec::with_capacity(s.items.len());
    for it in &s.items {
        if it.qty <= 0 {
            return Err(Error::Invalid("La cantidad tiene que ser 1 o más".into()));
        }
        let p = products::get(tx, it.product_id)?;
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
        let price = counter_price(tx, &p, paid.as_deref())?;
        lines.push((p, it.qty, price, it.discount_cents));
    }
    let money: Vec<Line> = lines
        .iter()
        .map(|(p, qty, price, discount)| Line {
            title: &p.title,
            kind: Some(p.kind),
            qty: *qty,
            unit_price_cents: *price,
            discount_cents: *discount,
        })
        .collect();
    let (subtotal, parts) = check_money(&money, s.discount_cents)?;
    check_second(
        s.payment_method,
        s.second_payment,
        subtotal - s.discount_cents,
    )?;
    tx.execute(
        "INSERT INTO sales (payment_method, subtotal_cents, discount_cents, total_cents, note, request_id, sold_at,
                            second_payment_method, second_payment_cents)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'), ?7, ?8)",
        params![
            s.payment_method.as_str(),
            subtotal,
            s.discount_cents,
            subtotal - s.discount_cents,
            s.note.as_deref().filter(|n| !n.trim().is_empty()),
            request_id,
            s.second_payment.map(|p| p.method.as_str()),
            s.second_payment.map(|p| p.cents)
        ],
    )?;
    let sale_id = tx.last_insert_rowid();
    for ((p, qty, price, discount), part) in lines.iter().zip(&parts) {
        tx.execute(
            "INSERT INTO sale_items (sale_id, product_id, title, qty, unit_price_cents, discount_cents, line_total_cents,
                                     sale_discount_share_cents)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![sale_id, p.id, p.title, qty, price, discount, price * qty - discount, part],
        )?;
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id) VALUES (?1, ?2, 'sale', ?3)",
            params![p.id, -qty, sale_id],
        )?;
    }
    Ok(sale_id)
}

/// One line of a sale made on a PC in online mode, with the title and price the PC had then.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentSaleItem {
    pub product_id: i64,
    pub title: String,
    pub qty: i64,
    pub unit_price_cents: i64,
    /// Off the whole line (rule 9).
    #[serde(default)]
    pub discount_cents: i64,
    /// What the product was on the PC, so the server checks the cap on books exactly as the PC did (rule 27).
    #[serde(default)]
    pub kind: Option<Kind>,
}

/// A sale a PC in online mode made from its own copy, and sends from its queue when it has a connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentSale {
    pub request_id: String,
    /// When the PC made the sale, by its clock, in UTC (`YYYY-MM-DD HH:MM:SS`).
    pub sold_at: String,
    /// When the PC sent it, by the same clock. The server compares it with its own to correct `sold_at`.
    pub sent_at: String,
    pub items: Vec<SentSaleItem>,
    pub payment_method: Payment,
    #[serde(default)]
    pub second_payment: Option<SecondPayment>,
    #[serde(default)]
    pub discount_cents: i64,
    pub note: Option<String>,
}

/// Check a sale before the PC puts it in its queue, and again when the server gets it: the same checks on
/// both sides, so a sale the PC queued is only refused for what the PC can't know (a product the server
/// doesn't have). Returns the subtotal.
pub fn check_sent(s: &SentSale) -> Result<(i64, Vec<i64>)> {
    if !is_uuid(s.request_id.trim()) {
        return Err(Error::Invalid(
            "El identificador de la venta no es válido".into(),
        ));
    }
    if s.items.is_empty() {
        return Err(Error::Invalid("La venta no tiene productos".into()));
    }
    let mut units: i64 = 0;
    for it in &s.items {
        if it.qty <= 0 {
            return Err(Error::Invalid("La cantidad tiene que ser 1 o más".into()));
        }
        if it.unit_price_cents < 0 {
            return Err(Error::Invalid("Un precio no puede ser negativo".into()));
        }
        // Every unit counted too: stock rule 10 adds them up per product.
        units = units
            .checked_add(it.qty)
            .ok_or_else(|| Error::Invalid("La venta es demasiado grande".into()))?;
    }
    let money: Vec<Line> = s
        .items
        .iter()
        .map(|it| Line {
            title: &it.title,
            kind: it.kind,
            qty: it.qty,
            unit_price_cents: it.unit_price_cents,
            discount_cents: it.discount_cents,
        })
        .collect();
    let (subtotal, parts) = check_money(&money, s.discount_cents)?;
    check_second(
        s.payment_method,
        s.second_payment,
        subtotal - s.discount_cents,
    )?;
    if !is_datetime(&s.sold_at) || !is_datetime(&s.sent_at) {
        return Err(Error::Invalid("La hora de la venta no es válida".into()));
    }
    Ok((subtotal, parts))
}

/// `YYYY-MM-DD HH:MM:SS`, a real date and time.
fn is_datetime(t: &str) -> bool {
    let b = t.as_bytes();
    let shape = b.len() == 19
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            13 | 16 => *c == b':',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return false;
    }
    let n = |from: usize, to: usize| t[from..to].parse::<u32>().unwrap_or(u32::MAX);
    let (year, month, day) = (n(0, 4), n(5, 7), n(8, 10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    // Past 2099 is a broken clock, and SQLite's date math stops at 9999.
    (2000..=2099).contains(&year)
        && (1..=days).contains(&day)
        && n(11, 13) < 24
        && n(14, 16) < 60
        && n(17, 19) < 60
}

/// A UUID as the screen makes it: 36 characters, hex digits and dashes in the usual places.
fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// Note of the movement that adds the stock an offline sale found missing (stock rule 11).
pub const OFFLINE_SHORT_NOTE: &str = "Venta sin conexión: faltaba stock";

/// Save a sale a PC made in online mode, maybe without a connection. Used by the server.
///
/// The sale already happened, so it is never refused for stock (sales rule 16): if stock is short, an
/// `auto_adjustment` adds what is missing first (stock rules 10 and 11). Titles and prices are the PC's
/// (rule 4). It counts on the day the PC made it (rule 26). The same `request_id` again returns the sale
/// already saved, as it is now.
pub fn record_sent(conn: &Connection, s: SentSale) -> Result<Sale> {
    // Upper or lower case, the same UUID is the same sale.
    let request_id = s.request_id.trim().to_ascii_lowercase();
    let tx = conn.unchecked_transaction()?;
    // Already saved first: a sale sent again after a lost answer is never checked again, so a change on
    // the PC since (its clock, say) can't turn it into a problem.
    let saved: Option<i64> = tx
        .query_row(
            "SELECT id FROM sales WHERE request_id = ?1",
            [&request_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = saved {
        drop(tx);
        return get(conn, id);
    }
    let (subtotal, parts) = check_sent(&s)?;
    // The PC's clock may be off: move the sale by the difference between its clock and ours. Less than
    // a minute is the trip over the network, not the clock. It can never be later than now (rule 26).
    // A sale later than its sending means the PC's clock was moved back in between: it takes the sending
    // time, because it can't be refused for that (rule 27).
    let (sold_at, now): (String, String) = tx.query_row(
        "WITH d (secs) AS (SELECT CAST(strftime('%s', 'now') AS INTEGER) - CAST(strftime('%s', ?2) AS INTEGER))
         SELECT datetime(min(?1, ?2), (CASE WHEN abs(secs) < 60 THEN 0 ELSE secs END) || ' seconds'),
                datetime('now')
           FROM d",
        [s.sold_at.as_str(), s.sent_at.as_str()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let sold_at = sold_at.min(now);
    tx.execute(
        "INSERT INTO sales (payment_method, subtotal_cents, discount_cents, total_cents, note, request_id, sold_at,
                            second_payment_method, second_payment_cents)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            s.payment_method.as_str(),
            subtotal,
            s.discount_cents,
            subtotal - s.discount_cents,
            s.note.as_deref().filter(|n| !n.trim().is_empty()),
            request_id,
            sold_at,
            s.second_payment.map(|p| p.method.as_str()),
            s.second_payment.map(|p| p.cents)
        ],
    )?;
    let sale_id = tx.last_insert_rowid();
    // Stock first, per product: the same product twice in the sale counts together.
    let mut seen = Vec::new();
    for it in &s.items {
        if seen.contains(&it.product_id) {
            continue;
        }
        seen.push(it.product_id);
        let p = products::get(&tx, it.product_id).map_err(|e| match e {
            Error::NotFound => Error::Invalid(format!(
                "La venta tiene un producto que no está en el catálogo (#{})",
                it.product_id
            )),
            e => e,
        })?;
        let wanted = s
            .items
            .iter()
            .filter(|o| o.product_id == p.id)
            .try_fold(0i64, |sum, o| sum.checked_add(o.qty))
            .ok_or_else(|| Error::Invalid("La cantidad de la venta es demasiado grande".into()))?;
        if wanted > p.stock_qty {
            tx.execute(
                "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id, note, created_at)
                 VALUES (?1, ?2, 'auto_adjustment', ?3, ?4, ?5)",
                params![p.id, wanted - p.stock_qty, sale_id, OFFLINE_SHORT_NOTE, sold_at],
            )?;
        }
    }
    for (it, part) in s.items.iter().zip(&parts) {
        let title = match it.title.trim() {
            "" => products::get(&tx, it.product_id)?.title,
            t => t.to_string(),
        };
        tx.execute(
            "INSERT INTO sale_items (sale_id, product_id, title, qty, unit_price_cents, discount_cents, line_total_cents,
                                     sale_discount_share_cents)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                sale_id,
                it.product_id,
                title,
                it.qty,
                it.unit_price_cents,
                it.discount_cents,
                it.unit_price_cents * it.qty - it.discount_cents,
                part
            ],
        )?;
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id, created_at)
             VALUES (?1, ?2, 'sale', ?3, ?4)",
            params![it.product_id, -it.qty, sale_id, sold_at],
        )?;
    }
    tx.commit()?;
    get(conn, sale_id)
}

/// A sale made away from the shop, at a fair, loaded later from the sheet it was written on (sales rules 17
/// to 21).
#[derive(Debug, Clone, Deserialize)]
pub struct LateSale {
    /// When the day of the fair started on the shop's clock, in UTC (`YYYY-MM-DD HH:MM:SS`). The screen works
    /// it out from the day typed, because the server's clock may be in another time zone.
    pub day_start: String,
    pub items: Vec<NewSaleItem>,
    pub payment_method: Payment,
    #[serde(default)]
    pub second_payment: Option<SecondPayment>,
    #[serde(default)]
    pub discount_cents: i64,
    pub note: Option<String>,
    #[serde(default)]
    pub request_id: Option<String>,
}

/// Note of the movement that adds the stock a fair sale found missing (sales rule 21).
pub const LATE_SHORT_NOTE: &str = "Venta cargada tarde: faltaba stock";

/// When a fair sale, or a purchase of what was sold there, counts: noon of its day, so the local day is right whatever the time zone; never later
/// than now. Refuses a bad date or a day that hasn't started yet (rule 21).
pub(crate) fn late_sold_at(conn: &Connection, day_start: &str) -> Result<String> {
    if !is_datetime(day_start) {
        return Err(Error::Invalid("La fecha no es válida".into()));
    }
    let (future, sold_at): (bool, String) = conn.query_row(
        "SELECT ?1 > datetime('now'), min(datetime(?1, '+12 hours'), datetime('now'))",
        [day_start],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if future {
        return Err(Error::Invalid(
            "La fecha no puede ser un día que todavía no llegó".into(),
        ));
    }
    Ok(sold_at)
}

/// The price a product had when `day_start` began (rules 20 and 24): the price before its first change
/// from then on, or today's price if it never changed since. A product created later gets its first price.
fn price_at(conn: &Connection, product_id: i64, day_start: &str) -> Result<i64> {
    conn.query_row(
        "SELECT coalesce((SELECT old_price_cents FROM price_changes
                           WHERE product_id = p.id AND created_at >= ?2
                           ORDER BY created_at, id LIMIT 1),
                         p.price_cents)
           FROM products p WHERE p.id = ?1",
        params![product_id, day_start],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(Error::NotFound)
}

#[derive(Debug, Clone, Serialize)]
pub struct DayPrice {
    pub product_id: i64,
    pub price_cents: i64,
}

/// The prices a fair sale would take, for the screen to show before saving.
pub fn prices_on_day(conn: &Connection, day_start: &str, ids: &[i64]) -> Result<Vec<DayPrice>> {
    if !is_datetime(day_start) {
        return Err(Error::Invalid("La fecha de la venta no es válida".into()));
    }
    ids.iter()
        .map(|&id| {
            Ok(DayPrice {
                product_id: id,
                price_cents: price_at(conn, id, day_start)?,
            })
        })
        .collect()
}

/// Load a fair sale (rules 17 to 21). It counts on its day, takes that day's prices, and keeps when it was
/// loaded (`created_at`). Short stock is not refused: the copies were sold, so an `auto_adjustment` adds
/// what is missing first. Its stock movements carry the sale's date. A `request_id` already saved returns
/// that sale and changes nothing.
pub fn create_late(conn: &Connection, s: LateSale) -> Result<Sale> {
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
    check_methods(s.payment_method, s.second_payment)?;
    let sold_at = late_sold_at(&tx, &s.day_start)?;
    if s.items.is_empty() {
        return Err(Error::Invalid("La venta no tiene productos".into()));
    }
    let mut lines = Vec::with_capacity(s.items.len());
    for it in &s.items {
        if it.qty <= 0 {
            return Err(Error::Invalid("La cantidad tiene que ser 1 o más".into()));
        }
        let p = products::get(&tx, it.product_id)?;
        let price = price_at(&tx, p.id, &s.day_start)?;
        lines.push((p, it.qty, price, it.discount_cents));
    }
    let money: Vec<Line> = lines
        .iter()
        .map(|(p, qty, price, discount)| Line {
            title: &p.title,
            kind: Some(p.kind),
            qty: *qty,
            unit_price_cents: *price,
            discount_cents: *discount,
        })
        .collect();
    let (subtotal, parts) = check_money(&money, s.discount_cents)?;
    check_second(
        s.payment_method,
        s.second_payment,
        subtotal - s.discount_cents,
    )?;
    tx.execute(
        "INSERT INTO sales (payment_method, subtotal_cents, discount_cents, total_cents, note, request_id, sold_at,
                            second_payment_method, second_payment_cents)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            s.payment_method.as_str(),
            subtotal,
            s.discount_cents,
            subtotal - s.discount_cents,
            s.note.as_deref().filter(|n| !n.trim().is_empty()),
            request_id,
            sold_at,
            s.second_payment.map(|p| p.method.as_str()),
            s.second_payment.map(|p| p.cents)
        ],
    )?;
    let sale_id = tx.last_insert_rowid();
    // Stock first, per product: the same product twice in the sale counts together.
    let mut seen = Vec::new();
    for (p, ..) in &lines {
        if seen.contains(&p.id) {
            continue;
        }
        seen.push(p.id);
        let wanted: i64 = lines
            .iter()
            .filter(|(o, ..)| o.id == p.id)
            .map(|(_, q, ..)| q)
            .sum();
        if wanted > p.stock_qty {
            tx.execute(
                "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id, note, created_at)
                 VALUES (?1, ?2, 'auto_adjustment', ?3, ?4, ?5)",
                params![p.id, wanted - p.stock_qty, sale_id, LATE_SHORT_NOTE, sold_at],
            )?;
        }
    }
    for ((p, qty, price, discount), part) in lines.iter().zip(&parts) {
        tx.execute(
            "INSERT INTO sale_items (sale_id, product_id, title, qty, unit_price_cents, discount_cents, line_total_cents,
                                     sale_discount_share_cents)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![sale_id, p.id, p.title, qty, price, discount, price * qty - discount, part],
        )?;
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id, created_at)
             VALUES (?1, ?2, 'sale', ?3, ?4)",
            params![p.id, -qty, sale_id, sold_at],
        )?;
    }
    tx.commit()?;
    get(conn, sale_id)
}

/// Cancel a sale and put back in stock what is still out: what was returned before came back already (rule 12).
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
    let given_back = tx.execute(
        "INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id, note)
         SELECT product_id, left_qty, 'return', sale_id, 'venta anulada'
           FROM (SELECT i.*, i.qty - coalesce((SELECT sum(r.qty) FROM sale_return_items r
                                                WHERE r.sale_item_id = i.id), 0) AS left_qty
                   FROM sale_items i WHERE i.sale_id = ?1)
          WHERE left_qty > 0 ORDER BY id",
        [id],
    )?;
    if given_back == 0 {
        return Err(Error::Invalid(
            "La venta ya se devolvió completa: no queda nada por anular".into(),
        ));
    }
    tx.execute("UPDATE sales SET status = 'voided' WHERE id = ?1", [id])?;
    tx.commit()?;
    get(conn, id)
}

pub fn get(conn: &Connection, id: i64) -> Result<Sale> {
    let mut second: (Option<String>, Option<i64>) = (None, None);
    let mut sale = conn
        .query_row(
            "SELECT id, status, payment_method, subtotal_cents, discount_cents, total_cents, note,
                    coalesce(sold_at, created_at), created_at, second_payment_method, second_payment_cents,
                    coalesce((SELECT sum(total_cents) FROM sale_returns WHERE sale_id = sales.id), 0),
                    (SELECT sale_id FROM sale_returns WHERE id = sales.exchange_return_id)
               FROM sales WHERE id = ?1",
            [id],
            |r| {
                second = (r.get(9)?, r.get(10)?);
                Ok(Sale {
                    id: r.get(0)?,
                    status: r.get(1)?,
                    payment_method: r.get(2)?,
                    second_payment: None,
                    subtotal_cents: r.get(3)?,
                    discount_cents: r.get(4)?,
                    total_cents: r.get(5)?,
                    returned_cents: r.get(11)?,
                    exchange_of: r.get(12)?,
                    note: r.get(6)?,
                    sold_at: r.get(7)?,
                    created_at: r.get(8)?,
                    items: vec![],
                    pending: false,
                })
            },
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    if let (Some(method), Some(cents)) = second {
        let method = Payment::parse(&method)?;
        sale.second_payment = Some(SecondPayment { method, cents });
    }
    let mut stmt = conn.prepare(
        "SELECT product_id, title, qty, unit_price_cents, discount_cents, line_total_cents, id,
                coalesce((SELECT sum(r.qty) FROM sale_return_items r WHERE r.sale_item_id = sale_items.id), 0)
           FROM sale_items WHERE sale_id = ?1 ORDER BY id",
    )?;
    sale.items = stmt
        .query_map([id], |r| {
            Ok(SaleItem {
                product_id: r.get(0)?,
                title: r.get(1)?,
                qty: r.get(2)?,
                unit_price_cents: r.get(3)?,
                discount_cents: r.get(4)?,
                line_total_cents: r.get(5)?,
                id: r.get(6)?,
                returned_qty: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(sale)
}

/// Sales on one local day (YYYY-MM-DD), newest first.
pub fn list_for_day(conn: &Connection, day: &str) -> Result<Vec<Sale>> {
    let ids: Vec<i64> = conn
        .prepare(
            "SELECT id FROM sales WHERE date(coalesce(sold_at, created_at), 'localtime') = ?1
          ORDER BY coalesce(sold_at, created_at) DESC, id DESC",
        )?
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
    use crate::open_in_memory;
    use crate::products::{create as create_product, get as get_product, tests::comic};

    fn sale(items: &[(i64, i64)], discount: i64) -> NewSale {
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
            discount_cents: discount,
            note: None,
            request_id: None,
            paid_day_start: None,
        }
    }

    fn late(day_start: &str, items: &[(i64, i64)], discount: i64) -> LateSale {
        LateSale {
            day_start: day_start.into(),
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
            discount_cents: discount,
            note: None,
            request_id: None,
        }
    }

    /// A price change at `at`, from `old` to the product's current price.
    fn changed_at(conn: &Connection, product_id: i64, old: i64, at: &str) {
        conn.execute(
            "INSERT INTO price_changes (product_id, old_price_cents, new_price_cents, created_at)
             SELECT id, ?2, price_cents, ?3 FROM products WHERE id = ?1",
            params![product_id, old, at],
        )
        .unwrap();
    }

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn a_fair_sale_counts_on_its_day_and_keeps_when_it_was_loaded() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 5)).unwrap();
        // Midnight in Argentina (UTC−3) is 03:00 UTC.
        let s = create_late(&conn, late("2026-12-10 03:00:00", &[(a.id, 2)], 100)).unwrap();
        assert_eq!(s.sold_at, "2026-12-10 15:00:00");
        assert!(s.created_at > s.sold_at);
        assert_eq!((s.subtotal_cents, s.total_cents), (2000, 1900));
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 3);
        // Its stock movement carries the sale's date (rule 21).
        let moved: String = conn
            .query_row(
                "SELECT created_at FROM stock_movements WHERE sale_id = ?1",
                [s.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(moved, s.sold_at);
    }

    #[test]
    fn a_fair_sale_takes_the_price_at_the_start_of_its_day() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1200, 9)).unwrap();
        // 800 until the 9th at noon, 1000 until the 10th after hours, 1200 since.
        changed_at(&conn, a.id, 800, "2026-12-09 15:00:00");
        conn.execute(
            "UPDATE price_changes SET new_price_cents = 1000 WHERE product_id = ?1",
            [a.id],
        )
        .unwrap();
        changed_at(&conn, a.id, 1000, "2026-12-10 23:00:00");
        let price = |day_start: &str| {
            create_late(&conn, late(day_start, &[(a.id, 1)], 0))
                .unwrap()
                .items[0]
                .unit_price_cents
        };
        assert_eq!(price("2026-12-08 03:00:00"), 800);
        // Changed during the 9th: the price before the change (owner, 2026-12-17).
        assert_eq!(price("2026-12-09 03:00:00"), 800);
        assert_eq!(price("2026-12-10 03:00:00"), 1000);
        assert_eq!(price("2026-12-11 03:00:00"), 1200);
        let shown = prices_on_day(&conn, "2026-12-09 03:00:00", &[a.id]).unwrap();
        assert_eq!(shown[0].price_cents, 800);
    }

    #[test]
    fn a_product_created_after_the_fair_takes_its_first_price() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 700, 3)).unwrap();
        // Created today at 500, raised to 700 a minute later: the fair, days ago, takes 500.
        changed_at(&conn, a.id, 500, "2099-01-01 00:00:00");
        let s = create_late(&conn, late("2026-12-10 03:00:00", &[(a.id, 1)], 0)).unwrap();
        assert_eq!(s.items[0].unit_price_cents, 500);
    }

    #[test]
    fn a_fair_sale_adds_the_missing_stock_first() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 500, 1)).unwrap();
        let s = create_late(
            &conn,
            late("2026-12-10 03:00:00", &[(a.id, 2), (a.id, 1)], 0),
        )
        .unwrap();
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 0);
        let (qty, note, at): (i64, String, String) = conn
            .query_row(
                "SELECT qty_delta, note, created_at FROM stock_movements
                  WHERE reason = 'auto_adjustment' AND sale_id = ?1",
                [s.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (qty, note.as_str(), at.as_str()),
            (2, LATE_SHORT_NOTE, s.sold_at.as_str())
        );
        // Voiding gives the stock back as usual.
        void(&conn, s.id).unwrap();
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 3);
    }

    #[test]
    fn a_fair_sale_can_be_today_but_never_in_the_future() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 500, 5)).unwrap();
        let utc = |modifier: &str| -> String {
            conn.query_row("SELECT datetime('now', ?1)", [modifier], |r| r.get(0))
                .unwrap()
        };
        let today = create_late(&conn, late(&utc("-1 hours"), &[(a.id, 1)], 0)).unwrap();
        assert!(today.sold_at <= utc("+0 seconds"));
        let err = create_late(&conn, late(&utc("+1 hours"), &[(a.id, 1)], 0)).unwrap_err();
        assert!(err.to_string().contains("todavía no llegó"), "{err}");
        for bad in ["2026-12-32 03:00:00", "ayer", ""] {
            assert!(create_late(&conn, late(bad, &[(a.id, 1)], 0)).is_err());
        }
        assert!(create_late(&conn, late("2026-12-10 03:00:00", &[(a.id, 1)], 501)).is_err());
        assert!(create_late(&conn, late("2026-12-10 03:00:00", &[], 0)).is_err());
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales"), 1);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 4);
    }

    #[test]
    fn a_fair_sale_sent_twice_is_saved_once() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 500, 5)).unwrap();
        let send = || {
            create_late(
                &conn,
                LateSale {
                    request_id: Some("7f1c2e0a-0d3b-4b8e-9a51-2f6c1d9e4b10".into()),
                    ..late("2026-12-10 03:00:00", &[(a.id, 1)], 0)
                },
            )
            .unwrap()
        };
        assert_eq!(send().id, send().id);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 4);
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

    /// A cup. Its category doesn't matter here, so it is made as a comic and turned into merch.
    fn merch(conn: &Connection, price: i64) -> i64 {
        let id = create_product(conn, &comic("Taza", "1", price, 9))
            .unwrap()
            .id;
        conn.execute("UPDATE products SET kind = 'other' WHERE id = ?1", [id])
            .unwrap();
        id
    }

    /// Lines are (product, quantity, line discount).
    fn discounted(items: &[(i64, i64, i64)], discount: i64) -> NewSale {
        let mut s = sale(&[], discount);
        s.items = items
            .iter()
            .map(|&(product_id, qty, discount_cents)| NewSaleItem {
                product_id,
                qty,
                discount_cents,
            })
            .collect();
        s
    }

    #[test]
    fn a_line_discount_comes_off_its_line_and_the_subtotal() {
        let conn = open_in_memory().unwrap();
        let cup = merch(&conn, 1000);
        let s = create(&conn, discounted(&[(cup, 2, 400)], 600)).unwrap();
        let i = &s.items[0];
        assert_eq!(
            (i.unit_price_cents, i.discount_cents, i.line_total_cents),
            (1000, 400, 1600)
        );
        assert_eq!((s.subtotal_cents, s.total_cents), (1600, 1000));
        // From 0 up to the whole line; the sale discount, up to what is left.
        create(&conn, discounted(&[(cup, 1, 1000)], 0)).unwrap();
        for (line, sale) in [(1001, 0), (-1, 0), (400, 601)] {
            assert!(create(&conn, discounted(&[(cup, 1, line)], sale)).is_err());
        }
        assert_eq!(get_product(&conn, cup).unwrap().stock_qty, 6);
    }

    const fn by(method: Payment, cents: i64) -> Option<SecondPayment> {
        Some(SecondPayment { method, cents })
    }

    #[test]
    fn a_sale_can_be_paid_with_two_methods_at_the_counter_at_a_fair_and_offline() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 9)).unwrap();
        let second = by(Payment::Transfer, 300);
        let s = create(
            &conn,
            NewSale {
                second_payment: second,
                ..sale(&[(a.id, 1)], 100)
            },
        )
        .unwrap();
        // Cash paid the other 600.
        assert_eq!((s.payment_method.as_str(), s.total_cents), ("cash", 900));
        assert_eq!(s.second_payment, second);
        let s = create_late(
            &conn,
            LateSale {
                second_payment: second,
                ..late("2026-12-10 03:00:00", &[(a.id, 1)], 0)
            },
        )
        .unwrap();
        assert_eq!(s.second_payment, second);
        let s = record_sent(
            &conn,
            SentSale {
                second_payment: second,
                ..sent("r1", "2026-12-10 12:00:00", &[(a.id, 1, 1000)])
            },
        )
        .unwrap();
        assert_eq!(s.second_payment, second);
        assert_eq!(void(&conn, s.id).unwrap().second_payment, second);
    }

    #[test]
    fn new_sales_cant_be_paid_with_other_but_old_ones_can_be_returned() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 5)).unwrap();
        let other = |first, second| NewSale {
            payment_method: first,
            second_payment: second,
            ..sale(&[(a.id, 1)], 0)
        };
        let part = SecondPayment {
            method: Payment::Other,
            cents: 400,
        };
        for s in [
            other(Payment::Other, None),
            other(Payment::Cash, Some(part)),
        ] {
            let error = create(&conn, s).unwrap_err().to_string();
            assert!(error.contains("ya no se usa"), "{error}");
        }
        let mut fair = late("2026-12-10 03:00:00", &[(a.id, 1)], 0);
        fair.payment_method = Payment::Other;
        assert!(create_late(&conn, fair).is_err());
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 5);

        // A sale from before keeps it, and its money goes back by it (rule 13).
        let old = create(&conn, sale(&[(a.id, 1)], 0)).unwrap();
        conn.execute(
            "UPDATE sales SET payment_method = 'other' WHERE id = ?1",
            [old.id],
        )
        .unwrap();
        let back = crate::returns::NewReturn {
            sale_id: old.id,
            items: vec![crate::returns::NewReturnItem {
                item_id: old.items[0].id,
                qty: 1,
                damaged: false,
            }],
            payment_method: Payment::Other,
        };
        assert_eq!(
            crate::returns::create(&conn, &back).unwrap().returned_cents,
            1000
        );
    }

    #[test]
    fn two_methods_must_differ_and_each_pay_a_part() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 9)).unwrap();
        // The total is 900: the discount counts first.
        for second in [
            by(Payment::Cash, 300),
            by(Payment::Card, 0),
            by(Payment::Card, -1),
            by(Payment::Card, 900),
            by(Payment::Card, 901),
        ] {
            let s = NewSale {
                second_payment: second,
                ..sale(&[(a.id, 1)], 100)
            };
            assert!(create(&conn, s).is_err(), "{second:?}");
        }
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales"), 0);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 9);
    }

    #[test]
    fn the_sale_discount_is_shared_by_what_is_left_of_each_line() {
        // The owner's example: $ 6.000 and $ 10.000 left, $ 1.600 off.
        assert_eq!(
            shares(160_000, &[600_000, 1_000_000], &[600_000, 1_000_000]),
            [60_000, 100_000]
        );
        // Rounded down; the cents left over go to the largest lines.
        assert_eq!(
            shares(100, &[333, 334, 333], &[333, 334, 333]),
            [33, 34, 33]
        );
        assert_eq!(shares(5, &[10, 30, 20], &[10, 30, 20]), [0, 3, 2]);
        // Only where there is room: the largest is full. With no room at all, they still add up.
        assert_eq!(shares(5, &[10, 30, 20], &[10, 2, 20]), [1, 2, 2]);
        assert_eq!(shares(399, &[1999, 1999], &[199, 199]), [200, 199]);
        assert_eq!(shares(0, &[0, 0], &[0, 0]), [0, 0]);
        assert_eq!(shares(i64::MAX, &[i64::MAX], &[i64::MAX]), [i64::MAX]);
    }

    #[test]
    fn a_cent_left_over_goes_to_a_line_with_room() {
        let conn = open_in_memory().unwrap();
        let book = create_product(&conn, &comic("A", "1", 1999, 9)).unwrap().id;
        let cup = merch(&conn, 1005);
        // 10 % of 3004 is 300: 199 and 100, and one cent the book, the largest, can't take.
        let sale = create(&conn, discounted(&[(book, 1, 0), (cup, 1, 0)], 300)).unwrap();
        assert_eq!(sale.total_cents, 2704);
        assert_eq!(sale_shares(&conn, &sale).unwrap(), [199, 101]);
        // The parts stay as sold, whatever the product turns into.
        conn.execute("UPDATE products SET kind = 'book' WHERE id = ?1", [cup])
            .unwrap();
        assert_eq!(sale_shares(&conn, &sale).unwrap(), [199, 101]);
        // A sale from before the parts were saved keeps the old way.
        conn.execute("UPDATE sale_items SET sale_discount_share_cents = NULL", [])
            .unwrap();
        assert_eq!(sale_shares(&conn, &sale).unwrap(), [200, 100]);
        // Two books and no room: only without that cent.
        let other = create_product(&conn, &comic("B", "1", 1999, 9)).unwrap().id;
        let two = [(book, 1, 0), (other, 1, 0)];
        assert!(create(&conn, discounted(&two, 399)).is_err());
        create(&conn, discounted(&two, 398)).unwrap();
    }

    #[test]
    fn books_and_comics_get_10_percent_off_at_most_counting_both_discounts() {
        let conn = open_in_memory().unwrap();
        let comic_id = create_product(&conn, &comic("A", "1", 1000, 9)).unwrap().id;
        let mut b = comic("B", "1", 1000, 9);
        b.fields.kind = Kind::Book;
        let book = create_product(&conn, &b).unwrap().id;
        let cup = merch(&conn, 1000);
        for id in [comic_id, book] {
            create(&conn, discounted(&[(id, 1, 100)], 0)).unwrap();
            create(&conn, discounted(&[(id, 1, 0)], 100)).unwrap();
            create(&conn, discounted(&[(id, 1, 60)], 40)).unwrap();
            for (line, sale) in [(101, 0), (0, 101), (60, 41)] {
                let err = create(&conn, discounted(&[(id, 1, line)], sale)).unwrap_err();
                assert!(err.to_string().contains("hasta 10 %"), "{err}");
            }
        }
        // Merch has no cap, but its sale discount is shared with the book.
        create(&conn, discounted(&[(cup, 1, 900), (book, 1, 0)], 0)).unwrap();
        create(&conn, discounted(&[(cup, 1, 0), (book, 1, 0)], 200)).unwrap();
        assert!(create(&conn, discounted(&[(cup, 1, 0), (book, 1, 0)], 202)).is_err());
    }

    #[test]
    fn a_fair_sale_has_the_same_discounts_and_cap() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 9)).unwrap();
        let day = |discount_cents| {
            let mut s = late("2026-12-10 03:00:00", &[(a.id, 1)], 0);
            s.items[0].discount_cents = discount_cents;
            create_late(&conn, s)
        };
        assert_eq!(day(100).unwrap().total_cents, 900);
        assert!(day(101).is_err());
    }

    #[test]
    fn a_sent_sale_is_checked_with_the_kind_the_pc_saw() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 9)).unwrap();
        let send = |id: &str, kind| {
            let mut s = sent(id, "2026-12-10 12:00:00", &[(a.id, 1, 1000)]);
            s.items[0].discount_cents = 500;
            s.items[0].kind = kind;
            record_sent(&conn, s)
        };
        assert!(send("r1", Some(Kind::Comic)).is_err());
        // It was merch on the PC, or it was queued before the cap: it already happened (rule 16).
        let s = send("r1", Some(Kind::Other)).unwrap();
        assert_eq!((s.items[0].discount_cents, s.total_cents), (500, 500));
        send("r2", None).unwrap();
    }

    const R1: &str = "7f1c2e0a-0d3b-4b8e-9a51-2f6c1d9e4b10";
    const R2: &str = "0b6a1f3e-52c4-4d7a-8e90-c13f5a2d7e64";

    /// SQLite's `datetime('now', <modifier>)`, the same clock the server reads.
    fn utc(modifier: &str) -> String {
        Connection::open_in_memory()
            .unwrap()
            .query_row("SELECT datetime('now', ?1)", [modifier], |r| r.get(0))
            .unwrap()
    }

    /// A sale sent now by a PC whose clock is right. `r1` and `r2` stand for two UUIDs.
    fn sent(request_id: &str, sold_at: &str, items: &[(i64, i64, i64)]) -> SentSale {
        let request_id = match request_id {
            "r1" => R1,
            "r2" => R2,
            other => other,
        };
        SentSale {
            request_id: request_id.into(),
            sold_at: sold_at.into(),
            sent_at: utc("+0 seconds"),
            items: items
                .iter()
                .map(|&(product_id, qty, unit_price_cents)| SentSaleItem {
                    product_id,
                    title: "Como la PC lo vio".into(),
                    qty,
                    unit_price_cents,
                    discount_cents: 0,
                    kind: Some(Kind::Comic),
                })
                .collect(),
            payment_method: Payment::Card,
            second_payment: None,
            discount_cents: 0,
            note: None,
        }
    }

    #[test]
    fn a_queued_sale_paid_with_other_still_goes_through() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 5)).unwrap();
        let mut first = sent("r1", "2026-12-10 22:50:00", &[(a.id, 1, 1000)]);
        first.payment_method = Payment::Other;
        assert_eq!(record_sent(&conn, first).unwrap().payment_method, "other");
        let mut second = sent("r2", "2026-12-10 22:55:00", &[(a.id, 1, 1000)]);
        second.second_payment = Some(SecondPayment {
            method: Payment::Other,
            cents: 400,
        });
        let paid = record_sent(&conn, second).unwrap().second_payment.unwrap();
        assert_eq!(paid.method, Payment::Other);
    }

    #[test]
    fn sent_sale_keeps_the_pcs_prices_titles_and_time() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        let s = record_sent(&conn, sent("r1", "2026-12-10 22:50:00", &[(a.id, 2, 450)])).unwrap();
        assert_eq!((s.subtotal_cents, s.total_cents), (900, 900));
        assert_eq!(s.items[0].title, "Como la PC lo vio");
        assert_eq!(s.items[0].unit_price_cents, 450);
        assert_eq!(s.sold_at, "2026-12-10 22:50:00");
        assert!(s.created_at > s.sold_at);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 3);
        // It counts on the day it was made, in local time (rule 26).
        let day: String = conn
            .query_row("SELECT date('2026-12-10 22:50:00', 'localtime')", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(list_for_day(&conn, &day).unwrap()[0].id, s.id);
        // Its stock movement carries the same time.
        let m = crate::stock::movements(&conn, a.id, 1).unwrap();
        assert_eq!(m[0].created_at, "2026-12-10 22:50:00");
    }

    #[test]
    fn sent_sale_with_short_stock_adds_an_auto_adjustment_first() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 1)).unwrap();
        let b = create_product(&conn, &comic("B", "1", 1000, 4)).unwrap();
        let s = record_sent(
            &conn,
            sent(
                "r1",
                "2026-12-10 12:00:00",
                &[(a.id, 2, 499), (a.id, 1, 499), (b.id, 1, 1000)],
            ),
        )
        .unwrap();
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 0);
        assert_eq!(get_product(&conn, b.id).unwrap().stock_qty, 3);
        let m = crate::stock::movements(&conn, a.id, 10).unwrap();
        let auto: Vec<_> = m.iter().filter(|m| m.reason == "auto_adjustment").collect();
        assert_eq!(auto.len(), 1);
        assert_eq!(auto[0].qty_delta, 2);
        assert_eq!(auto[0].sale_id, Some(s.id));
        assert_eq!(auto[0].note.as_deref(), Some(OFFLINE_SHORT_NOTE));
        // Only the short product gets one.
        let m = crate::stock::movements(&conn, b.id, 10).unwrap();
        assert!(m.iter().all(|m| m.reason != "auto_adjustment"));
        // It can't be undone by hand (stock rule 11), and it isn't in the hand-typed history.
        assert!(matches!(
            crate::stock::undo(&conn, auto[0].id),
            Err(Error::NotFound)
        ));
        assert!(crate::stock::history(&conn, 50).unwrap().is_empty());
        // Voiding gives back what the sale took, as usual.
        void(&conn, s.id).unwrap();
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 3);
    }

    #[test]
    fn sent_sale_is_saved_once() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        let first =
            record_sent(&conn, sent("r1", "2026-12-10 12:00:00", &[(a.id, 1, 499)])).unwrap();
        void(&conn, first.id).unwrap();
        let again =
            record_sent(&conn, sent("r1", "2026-12-10 12:00:00", &[(a.id, 1, 499)])).unwrap();
        assert_eq!((again.id, again.status.as_str()), (first.id, "voided"));
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 5);
    }

    #[test]
    fn sent_sale_time_is_moved_by_the_pcs_clock_error() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        // The PC's clock is 2 hours ahead. It sold 10 minutes before sending, by its own clock.
        let s = record_sent(
            &conn,
            SentSale {
                sent_at: utc("+2 hours"),
                ..sent("r1", &utc("+110 minutes"), &[(a.id, 1, 499)])
            },
        )
        .unwrap();
        let ten_minutes_ago = utc("-10 minutes");
        assert!(
            s.sold_at >= utc("-11 minutes") && s.sold_at <= ten_minutes_ago,
            "{}",
            s.sold_at
        );
        // 3 hours behind works the same way.
        let s = record_sent(
            &conn,
            SentSale {
                sent_at: utc("-3 hours"),
                ..sent("r2", &utc("-200 minutes"), &[(a.id, 1, 499)])
            },
        )
        .unwrap();
        assert!(
            s.sold_at >= utc("-21 minutes") && s.sold_at <= utc("-20 minutes"),
            "{}",
            s.sold_at
        );
    }

    #[test]
    fn a_clock_moved_back_before_sending_never_makes_a_problem() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        // Sold by a clock a day ahead, then the clock was fixed before sending.
        let s = record_sent(&conn, sent("r1", &utc("+1 day"), &[(a.id, 1, 499)])).unwrap();
        assert!(s.sold_at <= utc("+0 seconds"));
        // The answer got lost; sent again later, with the id in upper case and a sending time that no
        // longer fits: the same sale comes back, nothing is checked or saved again.
        let again = record_sent(
            &conn,
            SentSale {
                sent_at: "1999-01-01 00:00:00".into(),
                ..sent(&R1.to_uppercase(), "2026-12-10 12:00:00", &[(a.id, 1, 499)])
            },
        )
        .unwrap();
        assert_eq!(again.id, s.id);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 4);
    }

    #[test]
    fn checks_the_time_and_the_id_strictly() {
        for t in ["2026-12-10 12:00:00", "2024-02-29 23:59:59"] {
            assert!(is_datetime(t), "{t}");
        }
        for t in [
            "ayer",
            "2026-12-10T12:00:00",
            "2026-12-10 12:00",
            "2025-02-29 12:00:00",
            "2026-13-01 12:00:00",
            "2026-04-31 12:00:00",
            "2026-12-10 24:00:00",
            "1999-12-31 12:00:00",
            "2100-01-01 00:00:00",
            "2026-12-10 12:00:0x",
        ] {
            assert!(!is_datetime(t), "{t}");
        }
        assert!(is_uuid(R1) && is_uuid(&R1.to_uppercase()));
        for id in [
            "",
            "r1",
            &R1.replace('-', "x"),
            &format!("{R1}0"),
            "7f1c2e0a-0d3b-4b8e-9a51-2f6c1d9e4b1g",
        ] {
            assert!(!is_uuid(id), "{id}");
        }
    }

    #[test]
    fn bad_sent_sales_save_nothing() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 499, 5)).unwrap();
        record_sent(&conn, sent("r1", "2026-12-10 12:00:00", &[(a.id, 1, 499)])).unwrap();

        for bad in [
            sent("r2", "ayer", &[(a.id, 1, 499)]),
            sent("not-a-uuid", "2026-12-10 12:00:00", &[(a.id, 1, 499)]),
            sent("r2", "2026-12-10 12:00:00", &[]),
            sent("r2", "2026-12-10 12:00:00", &[(a.id, 0, 499)]),
            sent("r2", "2026-12-10 12:00:00", &[(a.id, 1, -1)]),
            sent("r2", "2026-12-10 12:00:00", &[(a.id, 1, 499), (999, 1, 10)]),
            sent("r2", "2026-12-10 12:00:00", &[(a.id, 1, i64::MAX)]).with_qty(2),
            sent(
                "r2",
                "2026-12-10 12:00:00",
                &[(a.id, i64::MAX, 0), (a.id, i64::MAX, 0)],
            ),
            sent(" ", "2026-12-10 12:00:00", &[(a.id, 1, 499)]),
            SentSale {
                discount_cents: 500,
                ..sent("r2", "2026-12-10 12:00:00", &[(a.id, 1, 499)])
            },
        ] {
            assert!(record_sent(&conn, bad).is_err());
        }
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 4);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    impl SentSale {
        fn with_qty(mut self, qty: i64) -> Self {
            self.items[0].qty = qty;
            self
        }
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

    /// A preorder picked up, paid on the website on the day that started at `paid` (rules 24 and 25).
    fn pickup(paid: &str, items: &[(i64, i64)]) -> NewSale {
        NewSale {
            payment_method: Payment::Web,
            paid_day_start: Some(paid.into()),
            ..sale(items, 0)
        }
    }

    #[test]
    fn a_preorder_picked_up_takes_the_price_of_its_payment_day_and_counts_today() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1200, 2)).unwrap();
        // 1000 until the 10th after hours, 1200 since.
        changed_at(&conn, a.id, 1000, "2026-12-10 23:00:00");
        let s = create(&conn, pickup("2026-12-10 03:00:00", &[(a.id, 1)])).unwrap();
        assert_eq!(s.payment_method, "web");
        assert_eq!((s.items[0].unit_price_cents, s.total_cents), (1000, 1000));
        // It counts on the pickup day, today.
        let today: String = conn
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(list_for_day(&conn, &today).unwrap()[0].id, s.id);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 1);
        // A counter sale: short stock is refused (rule 3).
        assert!(create(&conn, pickup("2026-12-10 03:00:00", &[(a.id, 2)])).is_err());
        // Voiding gives the stock back as usual.
        void(&conn, s.id).unwrap();
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 2);
    }

    #[test]
    fn a_preorder_picked_up_has_the_same_discounts_and_cap() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 5)).unwrap();
        let s = NewSale {
            discount_cents: 101,
            ..pickup("2026-12-10 03:00:00", &[(a.id, 1)])
        };
        assert!(create(&conn, s).unwrap_err().to_string().contains("10 %"));
        let s = NewSale {
            discount_cents: 100,
            ..pickup("2026-12-10 03:00:00", &[(a.id, 1)])
        };
        assert_eq!(create(&conn, s).unwrap().total_cents, 900);
    }

    #[test]
    fn web_goes_with_a_payment_day_never_in_the_future_and_never_split() {
        let conn = open_in_memory().unwrap();
        let a = create_product(&conn, &comic("A", "1", 1000, 9)).unwrap();
        let future: String = conn
            .query_row("SELECT datetime('now', '+1 hours')", [], |r| r.get(0))
            .unwrap();
        let bad = [
            // Web without its day.
            NewSale {
                payment_method: Payment::Web,
                ..sale(&[(a.id, 1)], 0)
            },
            // A payment day without web.
            NewSale {
                paid_day_start: Some("2026-12-10 03:00:00".into()),
                ..sale(&[(a.id, 1)], 0)
            },
            pickup(&future, &[(a.id, 1)]),
            pickup("ayer", &[(a.id, 1)]),
            // Never a second method, either way round.
            NewSale {
                second_payment: by(Payment::Cash, 300),
                ..pickup("2026-12-10 03:00:00", &[(a.id, 1)])
            },
            NewSale {
                second_payment: by(Payment::Web, 300),
                ..sale(&[(a.id, 1)], 0)
            },
        ];
        for s in bad {
            assert!(create(&conn, s).is_err());
        }
        // A fair sale is never paid on the website.
        let fair = LateSale {
            second_payment: by(Payment::Web, 300),
            ..late("2026-12-10 03:00:00", &[(a.id, 1)], 0)
        };
        assert!(create_late(&conn, fair).is_err());
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales"), 0);
        assert_eq!(get_product(&conn, a.id).unwrap().stock_qty, 9);
    }
}
