//! Bulk price changes (client request): pick many products, then set one
//! price, add/subtract an amount, or raise/lower by a percentage.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::products::{self, Kind};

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

const ALL_INACTIVE: &str = "Los productos elegidos están desactivados. Volver a buscar";

/// The shop rounds its own prices, the merch's, to $ 100 (rule 5).
const MERCH_STEP: i64 = 10_000;

/// Merch is rounded to the nearest $ 100. A book's or comic's price is the publisher's: never rounded (rule 8).
pub fn new_price(old: i64, mode: Mode, value: i64, kind: Kind) -> Result<i64> {
    let raw = match mode {
        Mode::Set => value,
        Mode::Amount => old + value,
        Mode::Percent => div_round(old * (10_000 + value), 10_000),
    };
    // Before rounding: a price a little below 0 would round up to 0 and pass (rule 4).
    if raw < 0 {
        return Err(Error::Invalid(format!(
            "Un precio de $ {} quedaría por debajo de cero",
            old / 100
        )));
    }
    Ok(match kind {
        // Only a price of 0 stays 0: rounding never makes a product free.
        Kind::Other if raw == 0 => 0,
        Kind::Other => (div_round(raw, MERCH_STEP) * MERCH_STEP).max(MERCH_STEP),
        Kind::Book | Kind::Comic => raw,
    })
}

/// What the change would do, without saving anything. A product made inactive since it was picked, e.g. on the
/// other PC, is left out (catalog rule 8).
pub fn preview(conn: &Connection, c: &BulkChange) -> Result<Vec<PreviewLine>> {
    if c.product_ids.is_empty() {
        return Err(Error::Invalid("Elegir al menos un producto".into()));
    }
    if c.mode == Mode::Percent && c.value <= -10_000 {
        return Err(Error::Invalid(
            "No se puede bajar un precio 100% o más".into(),
        ));
    }
    let mut lines = Vec::with_capacity(c.product_ids.len());
    for &id in &c.product_ids {
        let p = products::get(conn, id)?;
        if !p.active {
            continue;
        }
        lines.push(PreviewLine {
            product_id: id,
            new_price_cents: new_price(p.price_cents, c.mode, c.value, p.kind)?,
            title: p.title,
            old_price_cents: p.price_cents,
        });
    }
    if lines.is_empty() {
        return Err(Error::Invalid(ALL_INACTIVE.into()));
    }
    Ok(lines)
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

/// One row of a publisher's price list, as read from the file (rules 16 to 18): its code and its new price.
#[derive(Debug, Clone, Deserialize)]
pub struct ListRow {
    pub code: String,
    pub price_cents: i64,
}

/// A product a row of the list matched.
#[derive(Debug, Clone, Serialize)]
pub struct ImportLine {
    /// The row of the list, counted from 0 in what was sent.
    pub row: usize,
    pub product_id: i64,
    pub title: String,
    pub kind: Kind,
    pub code: String,
    pub old_price_cents: i64,
    /// The price in the list.
    pub list_price_cents: i64,
    /// What the product will cost: the list's price, merch rounded (rule 5).
    pub new_price_cents: i64,
    /// The code is shared with other products, e.g. variant covers (rule 22).
    pub shared: bool,
}

/// What importing a list would do (rules 19, 21 and 22). The `Vec<usize>` are rows of the list.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportPreview {
    pub lines: Vec<ImportLine>,
    /// Products that already have the list's price: left out.
    pub unchanged: usize,
    /// Rows whose code is in no product: to load by hand.
    pub missing: Vec<usize>,
    /// Rows with a code a spreadsheet rounded (catalog rule 4): not used.
    pub rounded: Vec<usize>,
    /// Rows that give one product two different prices: not used.
    pub repeated: Vec<usize>,
    /// Rows with a price of $ 0, e.g. a title out of stock: not used.
    pub zero: Vec<usize>,
}

/// Match each row of a publisher's list with the products that have its code as ISBN or barcode. Saves nothing.
pub fn preview_import(conn: &Connection, rows: &[ListRow]) -> Result<ImportPreview> {
    if rows.is_empty() {
        return Err(Error::Invalid(
            "La lista no tiene filas con código y precio. Revisar las columnas elegidas".into(),
        ));
    }
    let mut out = ImportPreview::default();
    let mut stmt = conn.prepare(
        "SELECT id, title, kind, price_cents FROM products
          WHERE active = 1 AND (isbn = ?1 OR barcode = ?1)
          ORDER BY title COLLATE NOCASE, id",
    )?;
    // Each product once: the row that set its price, and that price.
    let mut taken: std::collections::HashMap<i64, (usize, i64)> = Default::default();
    let mut unchanged_ids = std::collections::HashSet::new();
    // Products the list gives two different prices: they don't change (rule 21).
    let mut bad = std::collections::HashSet::new();
    for (row, r) in rows.iter().enumerate() {
        if r.price_cents < 0 {
            return Err(Error::Invalid(format!(
                "El precio de la fila {} es negativo. Revisar la columna del precio",
                row + 1
            )));
        }
        let code = products::clean_code(&r.code);
        if products::is_rounded_code(&code) || code.to_ascii_lowercase().contains("e+") {
            out.rounded.push(row);
            continue;
        }
        let found: Vec<(i64, String, String, i64)> = stmt
            .query_map([&code], |x| {
                Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        if found.is_empty() {
            out.missing.push(row);
            continue;
        }
        if r.price_cents == 0 {
            out.zero.push(row);
        }
        let shared = found.len() > 1;
        for (id, title, kind, old) in found {
            if let Some(&(first, price)) = taken.get(&id) {
                if price != r.price_cents {
                    out.repeated.extend([first, row]);
                    bad.insert(id);
                }
                continue;
            }
            taken.insert(id, (row, r.price_cents));
            // The product keeps its price. It counts above, so $ 0 and another price are two prices.
            if r.price_cents == 0 {
                continue;
            }
            let kind = match kind.as_str() {
                "other" => Kind::Other,
                "comic" => Kind::Comic,
                _ => Kind::Book,
            };
            let new = new_price(old, Mode::Set, r.price_cents, kind)?;
            if new == old {
                unchanged_ids.insert(id);
                continue;
            }
            out.lines.push(ImportLine {
                row,
                product_id: id,
                title,
                kind,
                code: code.clone(),
                old_price_cents: old,
                list_price_cents: r.price_cents,
                new_price_cents: new,
                shared,
            });
        }
    }
    out.repeated.sort_unstable();
    out.repeated.dedup();
    // Each row is listed once.
    let repeated = &out.repeated;
    out.zero.retain(|row| !repeated.contains(row));
    // Only the product given two prices stays out: other products those rows matched still change.
    out.lines.retain(|l| !bad.contains(&l.product_id));
    unchanged_ids.retain(|id| !bad.contains(id));
    out.unchanged = unchanged_ids.len();
    Ok(out)
}

/// One price to set from a list: the list's price, before rounding.
#[derive(Debug, Clone, Deserialize)]
pub struct ImportPrice {
    pub product_id: i64,
    pub price_cents: i64,
}

/// Set the prices of a publisher's list (rule 20): one bulk change of kind `import`, all or nothing, with the
/// file's name as its note. It can be undone like any other. Merch is rounded (rule 5), books and comics never.
pub fn apply_import(
    conn: &Connection,
    prices: &[ImportPrice],
    note: Option<&str>,
) -> Result<Applied> {
    if prices.is_empty() {
        return Err(Error::Invalid("No hay precios para cambiar".into()));
    }
    let mut seen = std::collections::HashSet::new();
    let tx = conn.unchecked_transaction()?;
    let mut new = Vec::with_capacity(prices.len());
    for p in prices {
        if !seen.insert(p.product_id) {
            return Err(Error::Invalid(
                "Un producto aparece dos veces en la lista. Revisar la lista".into(),
            ));
        }
        let product = products::get(&tx, p.product_id)?;
        // Made inactive since the preview (catalog rule 8).
        if !product.active {
            continue;
        }
        if p.price_cents < 0 {
            return Err(Error::Invalid(format!(
                "\"{}\": el precio no puede ser negativo",
                product.title
            )));
        }
        if p.price_cents == 0 {
            return Err(Error::Invalid(format!(
                "\"{}\": la lista trae precio $ 0. Cargar el precio a mano",
                product.title
            )));
        }
        new.push((
            p.product_id,
            new_price(product.price_cents, Mode::Set, p.price_cents, product.kind)?,
        ));
    }
    if new.is_empty() {
        return Err(Error::Invalid(ALL_INACTIVE.into()));
    }
    tx.execute(
        "INSERT INTO price_change_batches (mode, value, note) VALUES ('import', 0, ?1)",
        [note.map(str::trim).filter(|n| !n.is_empty())],
    )?;
    let applied = set_prices(&tx, tx.last_insert_rowid(), &new)?;
    tx.commit()?;
    Ok(applied)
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
    use crate::open_in_memory;
    use crate::products::{create, get, tests::comic};

    fn row(code: &str, price: i64) -> ListRow {
        ListRow {
            code: code.into(),
            price_cents: price,
        }
    }

    fn with_code(conn: &Connection, title: &str, isbn: &str, price: i64) -> i64 {
        let mut p = comic(title, "1", price, 0);
        p.fields.isbn = Some(isbn.into());
        p.fields.allow_shared_code = true;
        create(conn, &p).unwrap().id
    }

    #[test]
    fn a_publishers_list_matches_by_isbn_and_reports_what_it_cant_use() {
        let conn = open_in_memory().unwrap();
        let saga = with_code(&conn, "Saga", "9789877245585", 1_000_000);
        with_code(&conn, "Akira", "9788410007017", 2_000_000);
        // Variant covers share a code (rule 22).
        let a = with_code(&conn, "Batman #1", "9789871234567", 500_000);
        let b = with_code(&conn, "Batman #1 Variante", "9789871234567", 600_000);
        let mut by_barcode = comic("Spawn", "1", 300_000, 0);
        by_barcode.fields.barcode = Some("7791234567890".into());
        let spawn = create(&conn, &by_barcode).unwrap().id;

        let preview = preview_import(
            &conn,
            &[
                row("978-987-724-558-5", 1_150_000), // hyphens don't matter (rule 18)
                row("9788410007017", 2_000_000),     // same price: left out (rule 19)
                row("9789871234567", 550_000),
                row("7791234567890", 250_000), // lower: still applied (rule 19)
                row("9789999999999", 100_000), // not in the catalog (rule 21)
                row("9789880000000", 100_000), // rounded by a spreadsheet (rule 18)
                row("9.78988E+12", 100_000),
            ],
        )
        .unwrap();
        let lines: Vec<_> = preview
            .lines
            .iter()
            .map(|l| (l.product_id, l.old_price_cents, l.new_price_cents, l.shared))
            .collect();
        assert_eq!(
            lines,
            [
                (saga, 1_000_000, 1_150_000, false),
                (a, 500_000, 550_000, true),
                (b, 600_000, 550_000, true),
                (spawn, 300_000, 250_000, false),
            ]
        );
        assert_eq!(preview.unchanged, 1);
        assert_eq!(preview.missing, [4]);
        assert_eq!(preview.rounded, [5, 6]);
        assert!(preview.repeated.is_empty());
        // Nothing saved yet.
        assert_eq!(get(&conn, saga).unwrap().price_cents, 1_000_000);
    }

    #[test]
    fn bulk_changes_leave_out_a_product_made_inactive_after_picking_it() {
        let conn = open_in_memory().unwrap();
        let saga = with_code(&conn, "Saga", "9789877245585", 100_000);
        let akira = with_code(&conn, "Akira", "9788410007017", 100_000);
        products::set_active(&conn, akira, false).unwrap();
        let price = |id| get(&conn, id).unwrap().price_cents;
        let change = |product_ids| BulkChange {
            mode: Mode::Set,
            value: 200_000,
            product_ids,
            note: None,
        };
        let to = |product_id| ImportPrice {
            product_id,
            price_cents: 300_000,
        };

        assert_eq!(apply(&conn, &change(vec![saga, akira])).unwrap().changed, 1);
        assert_eq!((price(saga), price(akira)), (200_000, 100_000));
        let applied = apply_import(&conn, &[to(saga), to(akira)], None).unwrap();
        assert_eq!(applied.changed, 1);
        assert_eq!((price(saga), price(akira)), (300_000, 100_000));

        assert!(apply(&conn, &change(vec![akira])).is_err());
        assert!(apply_import(&conn, &[to(akira)], None).is_err());
    }

    #[test]
    fn undoing_a_bulk_change_reaches_products_made_inactive_since() {
        let conn = open_in_memory().unwrap();
        let saga = with_code(&conn, "Saga", "9789877245585", 100_000);
        let change = BulkChange {
            mode: Mode::Set,
            value: 200_000,
            product_ids: vec![saga],
            note: None,
        };
        let batch = apply(&conn, &change).unwrap().batch_id;
        products::set_active(&conn, saga, false).unwrap();
        undo(&conn, batch, false).unwrap();
        let p = get(&conn, saga).unwrap();
        assert_eq!((p.price_cents, p.active), (100_000, false));
    }

    #[test]
    fn a_product_given_two_prices_by_the_list_is_left_out() {
        let conn = open_in_memory().unwrap();
        with_code(&conn, "Saga", "9789877245585", 1_000_000);
        let akira = with_code(&conn, "Akira", "9788410007017", 2_000_000);
        let preview = preview_import(
            &conn,
            &[
                row("9789877245585", 1_100_000),
                row("9788410007017", 2_100_000),
                row("9789877245585", 1_200_000),
                row("9788410007017", 2_100_000), // the same price twice is fine
            ],
        )
        .unwrap();
        assert_eq!(preview.repeated, [0, 2]);
        let ids: Vec<_> = preview.lines.iter().map(|l| l.product_id).collect();
        assert_eq!(ids, [akira]);
        assert!(preview_import(&conn, &[]).is_err());
    }

    #[test]
    fn a_price_of_zero_in_the_list_is_left_to_load_by_hand() {
        let conn = open_in_memory().unwrap();
        let saga = with_code(&conn, "Saga", "9789877245585", 1_000_000);
        let akira = with_code(&conn, "Akira", "9788410007017", 2_000_000);
        with_code(&conn, "Batman", "9789871234567", 500_000);
        let preview = preview_import(
            &conn,
            &[
                row("9789877245585", 0),
                row("9788410007017", 2_100_000),
                row("9789877245585", 0), // every such row is listed
                row("9789999999999", 0), // not in the catalog: that is the reason shown
                row("9789871234567", 0), // $ 0 and another price are two prices
                row("9789871234567", 600_000),
            ],
        )
        .unwrap();
        assert_eq!(preview.zero, [0, 2]);
        assert_eq!(preview.missing, [3]);
        assert_eq!(preview.repeated, [4, 5]);
        assert_eq!(preview.unchanged, 0);
        let ids: Vec<_> = preview.lines.iter().map(|l| l.product_id).collect();
        assert_eq!(ids, [akira]);

        // Applying one is refused too, and nothing changes.
        let to = |product_id, price_cents| ImportPrice {
            product_id,
            price_cents,
        };
        let error = apply_import(&conn, &[to(akira, 2_100_000), to(saga, 0)], None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("$ 0"), "{error}");
        assert_eq!(get(&conn, akira).unwrap().price_cents, 2_000_000);
    }

    #[test]
    fn a_repeated_row_still_changes_the_other_products_it_matched() {
        let conn = open_in_memory().unwrap();
        // P has the code as ISBN and another as barcode; Q has P's ISBN as its barcode.
        let mut p = comic("P", "1", 1_000_000, 0);
        p.fields.isbn = Some("9789877245585".into());
        p.fields.barcode = Some("7791234567890".into());
        let p = create(&conn, &p).unwrap().id;
        let mut q = comic("Q", "1", 1_000_000, 0);
        q.fields.barcode = Some("9789877245585".into());
        q.fields.allow_shared_code = true;
        let q = create(&conn, &q).unwrap().id;
        let preview = preview_import(
            &conn,
            &[
                row("9789877245585", 1_100_000),
                row("7791234567890", 1_200_000),
            ],
        )
        .unwrap();
        assert_eq!(preview.repeated, [0, 1]);
        let ids: Vec<_> = preview.lines.iter().map(|l| l.product_id).collect();
        assert_eq!(ids, [q]);
        assert_ne!(ids, [p]);
    }

    #[test]
    fn importing_is_one_change_that_rounds_only_merch_and_can_be_undone() {
        let conn = open_in_memory().unwrap();
        let saga = with_code(&conn, "Saga", "9789877245585", 1_000_000);
        let cup = create(&conn, &comic("Taza", "1", 1_000_000, 0)).unwrap().id;
        conn.execute("UPDATE products SET kind = 'other' WHERE id = ?1", [cup])
            .unwrap();
        let prices = [
            ImportPrice {
                product_id: saga,
                price_cents: 1_123_450,
            },
            ImportPrice {
                product_id: cup,
                price_cents: 1_123_450,
            },
        ];
        let applied = apply_import(&conn, &prices, Some("aumentos-ivrea.xlsx")).unwrap();
        assert_eq!(applied.changed, 2);
        assert_eq!(get(&conn, saga).unwrap().price_cents, 1_123_450); // a book: never rounded
        assert_eq!(get(&conn, cup).unwrap().price_cents, 1_120_000); // merch: to $ 100
        let batch = &history(&conn, 10).unwrap()[0];
        assert_eq!(batch.mode, "import");
        assert_eq!(batch.note.as_deref(), Some("aumentos-ivrea.xlsx"));

        undo(&conn, applied.batch_id, false).unwrap();
        assert_eq!(get(&conn, saga).unwrap().price_cents, 1_000_000);

        // All or nothing: one bad price changes none.
        let bad = [
            ImportPrice {
                product_id: saga,
                price_cents: 1_500_000,
            },
            ImportPrice {
                product_id: cup,
                price_cents: -1,
            },
        ];
        assert!(apply_import(&conn, &bad, None).is_err());
        assert_eq!(get(&conn, saga).unwrap().price_cents, 1_000_000);
        assert!(apply_import(&conn, &[], None).is_err());
        let twice = [prices[0].clone(), prices[0].clone()];
        assert!(apply_import(&conn, &twice, None).is_err());
    }

    #[test]
    fn computes_new_prices() {
        let book = |old, mode, value| new_price(old, mode, value, Kind::Book);
        assert_eq!(book(499, Mode::Set, 599).unwrap(), 599);
        assert_eq!(book(499, Mode::Amount, 100).unwrap(), 599);
        assert_eq!(book(499, Mode::Amount, -100).unwrap(), 399);
        assert_eq!(book(1000, Mode::Percent, 1000).unwrap(), 1100);
        assert_eq!(book(499, Mode::Percent, 1000).unwrap(), 549); // 548.9
        assert_eq!(book(1000, Mode::Percent, -2500).unwrap(), 750);
        assert!(book(100, Mode::Amount, -200).is_err());
    }

    #[test]
    fn merch_is_rounded_to_100_pesos_and_books_never() {
        let merch = |old, mode, value| new_price(old, mode, value, Kind::Other);
        assert_eq!(merch(1_000_000, Mode::Percent, 1234).unwrap(), 1_120_000); // $ 11.234
        assert_eq!(merch(1_000_000, Mode::Amount, 5_000).unwrap(), 1_010_000); // $ 10.050: half goes up
        assert_eq!(merch(1_000_000, Mode::Amount, 4_999).unwrap(), 1_000_000);
        assert_eq!(merch(1_000_000, Mode::Set, 909_050).unwrap(), 910_000);
        for kind in [Kind::Book, Kind::Comic] {
            assert_eq!(
                new_price(1_000_000, Mode::Percent, 1234, kind).unwrap(),
                1_123_400
            );
        }
        // Rounding never makes a product free: $ 33 goes to $ 100. A price set to 0 on purpose stays.
        assert_eq!(merch(3_000, Mode::Percent, 1000).unwrap(), 10_000);
        assert_eq!(merch(3_000, Mode::Set, 1).unwrap(), 10_000);
        assert_eq!(merch(3_000, Mode::Set, 0).unwrap(), 0);
        // $ 20 below 0 is refused, not rounded up to 0.
        assert!(merch(10_000, Mode::Amount, -12_000).is_err());
    }

    #[test]
    fn one_change_rounds_only_the_merch_in_it() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("A", "1", 1_000_000, 0)).unwrap().id;
        let cup = create(&conn, &comic("Taza", "1", 1_000_000, 0)).unwrap().id;
        conn.execute("UPDATE products SET kind = 'other' WHERE id = ?1", [cup])
            .unwrap();
        let change = BulkChange {
            product_ids: vec![a, cup],
            mode: Mode::Percent,
            value: 1234,
            note: None,
        };
        let batch = apply(&conn, &change).unwrap().batch_id;
        let price = |id| get(&conn, id).unwrap().price_cents;
        assert_eq!((price(a), price(cup)), (1_123_400, 1_120_000));
        // Undoing puts back the exact old price.
        undo(&conn, batch, false).unwrap();
        assert_eq!((price(a), price(cup)), (1_000_000, 1_000_000));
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
