use rusqlite::{Connection, OptionalExtension, Row, named_params, params};
use serde::{Deserialize, Serialize};

use crate::contributors::{self, Contributor};
use crate::error::{Error, Result};
use crate::tags;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Book,
    Comic,
    Other,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Book => "book",
            Kind::Comic => "comic",
            Kind::Other => "other",
        }
    }

    fn parse(s: &str) -> rusqlite::Result<Self> {
        match s {
            "book" => Ok(Kind::Book),
            "comic" => Ok(Kind::Comic),
            "other" => Ok(Kind::Other),
            _ => Err(rusqlite::Error::InvalidColumnType(
                0,
                "kind".into(),
                rusqlite::types::Type::Text,
            )),
        }
    }
}

/// What lists and the cart need. `Detail` has the rest.
#[derive(Debug, Clone, Serialize)]
pub struct Product {
    pub id: i64,
    /// The internal code: a number the app gives each product when it is created, never typed.
    /// Clerks type it to find a product. Merch has no other code.
    pub sku: Option<String>,
    pub kind: Kind,
    pub isbn: Option<String>,
    pub barcode: Option<String>,
    pub title: String,
    pub authors: Option<String>,
    pub publisher: Option<String>,
    pub series: Option<String>,
    pub issue_number: Option<String>,
    pub volume: Option<String>,
    pub edition: Option<String>,
    pub variant: Option<String>,
    pub is_preorder: bool,
    pub price_cents: i64,
    pub stock_qty: i64,
    /// Inactive products are hidden from the counter, never deleted (catalog rules 8 and 27).
    pub active: bool,
}

/// Everything the edit form shows.
#[derive(Debug, Clone, Serialize)]
pub struct Detail {
    #[serde(flatten)]
    pub product: Product,
    pub series_total: Option<i64>,
    pub format: Option<String>,
    pub pages: Option<i64>,
    pub release_date: Option<String>,
    /// Only in the form, never in lists (prices rule 14).
    pub cost_cents: i64,
    pub contributors: Vec<Contributor>,
    pub tag_ids: Vec<i64>,
}

/// Editable fields, used to create and to update. An update replaces them all, so the form
/// must send every field: one left out is cleared.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Fields {
    pub kind: Kind,
    /// The internal code (catalog rule 9), e.g. the one on the sticker from the shop's old system. Empty means
    /// "the next number" when creating and "keep it" when editing, so it is the one field an update doesn't clear.
    pub sku: Option<String>,
    pub isbn: Option<String>,
    pub barcode: Option<String>,
    pub title: String,
    pub contributors: Vec<Contributor>,
    /// Publisher name, created if new.
    pub publisher: Option<String>,
    pub series: Option<String>,
    pub issue_number: Option<String>,
    pub volume: Option<String>,
    pub series_total: Option<i64>,
    pub edition: Option<String>,
    pub variant: Option<String>,
    pub format: Option<String>,
    pub pages: Option<i64>,
    /// YYYY-MM-DD
    pub release_date: Option<String>,
    pub is_preorder: bool,
    pub price_cents: i64,
    /// What the product costs the shop (prices rules 11 and 12). 0 means "no cost".
    pub cost_cents: i64,
    pub tag_ids: Vec<i64>,
    /// Variant covers and reprints can share a code. Off by default to catch typing mistakes.
    pub allow_shared_code: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NewProduct {
    #[serde(flatten)]
    pub fields: Fields,
    #[serde(default)]
    pub initial_stock: i64,
}

const COLUMNS: &str = "p.id, p.kind, p.isbn, p.barcode, p.title, p.authors, pub.name, p.series,
     p.issue_number, p.volume, p.edition, p.variant, p.is_preorder, p.price_cents, p.stock_qty, p.sku,
     p.active";
const FROM: &str = "products p LEFT JOIN publishers pub ON pub.id = p.publisher_id";

fn from_row(r: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: r.get(0)?,
        kind: Kind::parse(&r.get::<_, String>(1)?)?,
        isbn: r.get(2)?,
        barcode: r.get(3)?,
        title: r.get(4)?,
        authors: r.get(5)?,
        publisher: r.get(6)?,
        series: r.get(7)?,
        issue_number: r.get(8)?,
        volume: r.get(9)?,
        edition: r.get(10)?,
        variant: r.get(11)?,
        is_preorder: r.get(12)?,
        price_cents: r.get(13)?,
        stock_qty: r.get(14)?,
        sku: r.get(15)?,
        active: r.get(16)?,
    })
}

fn blank_to_none(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// "978-987-724-558-5" and "9789877245585" are the same code. Codes that aren't plain
/// numbers are only trimmed.
pub(crate) fn clean_code(code: &str) -> String {
    let code = code.trim();
    let bare: String = code
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '\u{2013}'))
        .collect();
    let digits = bare.strip_suffix(['X', 'x']).unwrap_or(&bare);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        bare
    } else {
        code.to_owned()
    }
}

/// Whether one of the tags is a merch category.
fn has_category(conn: &Connection, tag_ids: &[i64]) -> Result<bool> {
    let ids = serde_json::to_string(tag_ids).map_err(std::io::Error::from)?;
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM tags t JOIN tag_groups g ON g.id = t.group_id
                         WHERE g.key = 'category' AND t.id IN (SELECT value FROM json_each(?1)))",
        [ids],
        |r| r.get(0),
    )?)
}

/// A spreadsheet that treats a 13-digit code as a number saves 9789877245585 as
/// 9789880000000. Some of those even have a valid check digit.
pub fn is_rounded_code(code: &str) -> bool {
    code.len() == 13 && code.ends_with("000000") && code.bytes().all(|b| b.is_ascii_digit())
}

fn checked_code(code: &Option<String>) -> Result<Option<String>> {
    let Some(code) = blank_to_none(code).map(clean_code) else {
        return Ok(None);
    };
    if is_rounded_code(&code) {
        return Err(Error::Invalid(format!(
            "Una planilla redondeó el código {code}. Escanear el código real"
        )));
    }
    Ok(Some(code))
}

/// A product just loaded: a new one, or an inactive size made active again (catalog rule 29).
#[derive(Debug, Clone, Serialize)]
pub struct Loaded {
    #[serde(flatten)]
    pub product: Product,
    pub reactivated: bool,
}

/// Load a product from the form.
pub fn load(conn: &Connection, p: &NewProduct) -> Result<Loaded> {
    let tx = conn.unchecked_transaction()?;
    tags::check_active(&tx, None, &p.fields.tag_ids)?;
    let (id, reactivated) = insert_or_reactivate(&tx, p)?;
    tx.commit()?;
    Ok(Loaded {
        product: get(conn, id)?,
        reactivated,
    })
}

/// `load`, for callers that don't need to know whether it was an inactive one.
pub fn create(conn: &Connection, p: &NewProduct) -> Result<Product> {
    Ok(load(conn, p)?.product)
}

/// `create` without its own transaction, for callers that add many products in one.
pub fn insert(conn: &Connection, p: &NewProduct) -> Result<i64> {
    Ok(insert_or_reactivate(conn, p)?.0)
}

/// The product's id, and whether it is an inactive size made active again (catalog rule 29).
fn insert_or_reactivate(conn: &Connection, p: &NewProduct) -> Result<(i64, bool)> {
    if p.initial_stock < 0 {
        return Err(Error::Invalid(
            "El stock inicial no puede ser negativo".into(),
        ));
    }
    if p.fields.price_cents < 0 {
        return Err(Error::Invalid("El precio no puede ser negativo".into()));
    }
    if p.fields.kind == Kind::Other
        && let Some(size) = blank_to_none(&p.fields.variant)
        && let Some(same) = find_size(conn, 0, p.fields.title.trim(), size)?
        && !same.active
    {
        reactivate_size(conn, same.id, p)?;
        return Ok((same.id, true));
    }
    // The price goes in here, so setting it doesn't count as a price change in the history.
    conn.execute(
        "INSERT INTO products (kind, title, price_cents) VALUES (?1, '', ?2)",
        params![p.fields.kind.as_str(), p.fields.price_cents],
    )?;
    let id = conn.last_insert_rowid();
    assign_internal_code(conn, id)?;
    write_fields(conn, id, &p.fields)?;
    add_initial_stock(conn, id, p.initial_stock)?;
    Ok((id, false))
}

fn add_initial_stock(conn: &Connection, id: i64, qty: i64) -> Result<()> {
    if qty > 0 {
        conn.execute(
            "INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (?1, ?2, 'initial')",
            params![id, qty],
        )?;
    }
    Ok(())
}

/// Catalog rule 29: an inactive size loaded again keeps its code, stock and history, and takes the price, cost
/// and tags just loaded. The initial stock is added to what it had.
fn reactivate_size(conn: &Connection, id: i64, p: &NewProduct) -> Result<()> {
    check_fields(conn, &p.fields)?;
    conn.execute(
        "UPDATE products SET active = 1, price_cents = ?2, cost_cents = ?3, updated_at = datetime('now')
          WHERE id = ?1",
        params![id, p.fields.price_cents, p.fields.cost_cents],
    )?;
    tags::set(conn, id, &p.fields.tag_ids)?;
    add_initial_stock(conn, id, p.initial_stock)
}

/// Make a product inactive, or active again (catalog rule 27). Nothing else changes, its stock neither.
pub fn set_active(conn: &Connection, id: i64, active: bool) -> Result<Product> {
    let changed = conn.execute(
        "UPDATE products SET active = ?2, updated_at = datetime('now') WHERE id = ?1",
        params![id, active],
    )?;
    if changed == 0 {
        return Err(Error::NotFound);
    }
    get(conn, id)
}

/// Give a product the next internal code: one more than the highest numeric code so far.
fn assign_internal_code(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "UPDATE products
            SET sku = (SELECT CAST(COALESCE(MAX(CAST(sku AS INTEGER)), 0) + 1 AS TEXT)
                         FROM products WHERE sku GLOB '[0-9]*' AND sku NOT GLOB '*[^0-9]*')
          WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

/// Edit a product. Stock is not editable here: use stock movements.
pub fn update(conn: &Connection, id: i64, fields: &Fields) -> Result<Product> {
    let tx = conn.unchecked_transaction()?;
    let old = get(&tx, id)?;
    if old.kind != Kind::Other && fields.kind == Kind::Other {
        return Err(Error::Invalid(
            "Un libro o cómic no puede pasar a merch. Cargar el merch como producto nuevo".into(),
        ));
    }
    tags::check_active(&tx, Some(id), &fields.tag_ids)?;
    write_fields(&tx, id, fields)?;
    tx.commit()?;
    get(conn, id)
}

/// The checks that don't depend on which product it is.
fn check_fields(conn: &Connection, f: &Fields) -> Result<()> {
    if f.title.trim().is_empty() {
        return Err(Error::Invalid("Falta el título".into()));
    }
    if f.price_cents < 0 {
        return Err(Error::Invalid("El precio no puede ser negativo".into()));
    }
    if f.cost_cents < 0 {
        return Err(Error::Invalid("El costo no puede ser negativo".into()));
    }
    if f.pages.is_some_and(|n| n <= 0) || f.series_total.is_some_and(|n| n <= 0) {
        return Err(Error::Invalid(
            "Las páginas y el total de la serie tienen que ser más de cero".into(),
        ));
    }
    if let Some(date) = blank_to_none(&f.release_date) {
        let valid: bool = conn.query_row("SELECT ?1 IS date(?1)", [date], |r| r.get(0))?;
        if !valid {
            return Err(Error::Invalid("La fecha de salida no es válida".into()));
        }
    }
    if f.kind == Kind::Other && !has_category(conn, &f.tag_ids)? {
        return Err(Error::Invalid(
            "Elegir una categoría para el merch: taza, remera, juguete…".into(),
        ));
    }
    if f.kind == Kind::Other
        && (blank_to_none(&f.isbn).is_some() || blank_to_none(&f.barcode).is_some())
    {
        return Err(Error::Invalid(
            "El merch no lleva ISBN ni código de barras. Usar el código interno".into(),
        ));
    }
    if f.kind == Kind::Other && f.is_preorder {
        return Err(Error::Invalid("El merch no puede ser preventa".into()));
    }
    Ok(())
}

fn write_fields(conn: &Connection, id: i64, f: &Fields) -> Result<()> {
    check_fields(conn, f)?;
    let title = f.title.trim();
    // The form sends the code back on every save: only a changed one is checked, so an automatic code longer
    // than what can be typed (rule 9) never blocks editing.
    let current: Option<String> =
        conn.query_row("SELECT sku FROM products WHERE id = ?1", [id], |r| r.get(0))?;
    let sku = match blank_to_none(&f.sku) {
        Some(typed) if Some(typed) != current.as_deref() => {
            Some(checked_internal_code(conn, id, typed)?)
        }
        _ => None,
    };
    let isbn = checked_code(&f.isbn)?;
    let barcode = checked_code(&f.barcode)?;
    if f.kind == Kind::Other
        && let Some(size) = blank_to_none(&f.variant)
    {
        check_size_free(conn, id, title, size)?;
    }
    if !f.allow_shared_code {
        for code in [&isbn, &barcode].into_iter().flatten() {
            check_not_shared(conn, id, code)?;
        }
    }
    let publisher_id = match blank_to_none(&f.publisher) {
        Some(name) => Some(ensure_publisher(conn, name)?),
        None => None,
    };
    let authors = contributors::set(conn, id, &f.contributors)?;
    conn.prepare_cached(
        "UPDATE products
                SET kind = :kind, isbn = :isbn, barcode = :barcode, title = :title,
                    authors = :authors, publisher_id = :publisher_id, series = :series,
                    issue_number = :issue_number, volume = :volume, series_total = :series_total,
                    edition = :edition, variant = :variant, format = :format, pages = :pages,
                    release_date = :release_date, is_preorder = :is_preorder,
                    price_cents = :price_cents, cost_cents = :cost_cents, sku = COALESCE(:sku, sku), updated_at = datetime('now')
              WHERE id = :id",
    )?
    .execute(named_params! {
        ":id": id,
        ":kind": f.kind.as_str(),
        ":isbn": isbn,
        ":barcode": barcode,
        ":title": title,
        ":authors": authors,
        ":publisher_id": publisher_id,
        ":series": blank_to_none(&f.series),
        ":issue_number": blank_to_none(&f.issue_number),
        ":volume": blank_to_none(&f.volume),
        ":series_total": f.series_total,
        ":edition": blank_to_none(&f.edition),
        ":variant": blank_to_none(&f.variant),
        ":format": blank_to_none(&f.format),
        ":pages": f.pages,
        ":release_date": blank_to_none(&f.release_date),
        ":is_preorder": f.is_preorder,
        ":price_cents": f.price_cents,
        ":cost_cents": f.cost_cents,
        ":sku": sku,
    })?;
    tags::set(conn, id, &f.tag_ids)
}

/// Longest internal code that can be typed in (catalog rule 9). Longer ones would also break the next automatic
/// number, which is counted as an integer.
const MAX_CODE_DIGITS: usize = 6;

/// Catalog rule 9: an internal code typed in is only digits, 6 at most, without leading zeros ("045213" is saved
/// as "45213"), and no other product has it. Returns it as it is saved.
fn checked_internal_code(conn: &Connection, id: i64, typed: &str) -> Result<String> {
    if !typed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::Invalid(
            "El código interno lleva solo números. Revisar lo escrito".into(),
        ));
    }
    let sku = typed.trim_start_matches('0');
    if sku.is_empty() {
        return Err(Error::Invalid(
            "El código interno no puede ser 0. Escribir otro número o dejarlo vacío".into(),
        ));
    }
    if sku.len() > MAX_CODE_DIGITS {
        return Err(Error::Invalid(format!(
            "El código interno lleva {MAX_CODE_DIGITS} números como mucho. Revisar lo escrito"
        )));
    }
    let other: Option<(String, bool)> = conn
        .query_row(
            "SELECT title, active FROM products WHERE sku = ?1 AND id <> ?2",
            params![sku, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match other {
        Some((title, active)) => Err(Error::Invalid(format!(
            "El código interno {sku} ya lo tiene \"{title}\"{}. Usar otro",
            if active { "" } else { ", desactivado" }
        ))),
        None => Ok(sku.to_owned()),
    }
}

/// A merch product that already has a title and size.
struct SameSize {
    id: i64,
    sku: Option<String>,
    active: bool,
}

/// Catalog rule 19: two merch products with the same title never have the same size, case ignored, and inactive
/// ones count.
fn check_size_free(conn: &Connection, id: i64, title: &str, size: &str) -> Result<()> {
    let Some(same) = find_size(conn, id, title, size)? else {
        return Ok(());
    };
    Err(Error::Invalid(if same.active {
        format!("Ya hay un \"{title}\" en talle {size}. Usar otro talle")
    } else {
        format!(
            "Ya hay un \"{title}\" en talle {size}, desactivado (código interno {}). Reactivarlo o usar otro talle",
            same.sku.unwrap_or_default()
        )
    }))
}

/// The merch product, other than `id`, with this title and size. Compared in Rust, because SQLite's `NOCASE`
/// ignores case only for ASCII: "Única" and "ÚNICA" would pass.
fn find_size(conn: &Connection, id: i64, title: &str, size: &str) -> Result<Option<SameSize>> {
    let (title_key, size_key) = (title.to_lowercase(), size.to_lowercase());
    let mut stmt = conn.prepare_cached(
        "SELECT title, variant, id, sku, active FROM products
          WHERE id <> ?1 AND kind = 'other' AND variant IS NOT NULL ORDER BY active DESC",
    )?;
    let mut rows = stmt.query([id])?;
    while let Some(r) = rows.next()? {
        let (t, v): (String, String) = (r.get(0)?, r.get(1)?);
        if t.to_lowercase() == title_key && v.to_lowercase() == size_key {
            return Ok(Some(SameSize {
                id: r.get(2)?,
                sku: r.get(3)?,
                active: r.get(4)?,
            }));
        }
    }
    Ok(None)
}

/// One size to add with `add_sizes`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NewSize {
    pub variant: String,
    #[serde(default)]
    pub initial_stock: i64,
}

/// Catalog rules 16 to 18: create other sizes of a merch item, each its own product with its own internal code
/// and stock. They copy its title, price, cost and its Categoría, Marca and Personaje tags. A size that an
/// inactive product has makes that one active again (rule 29). All or nothing.
pub fn add_sizes(conn: &Connection, id: i64, sizes: &[NewSize]) -> Result<Vec<Loaded>> {
    let tx = conn.unchecked_transaction()?;
    let original = get(&tx, id)?;
    if original.kind != Kind::Other {
        return Err(Error::Invalid(
            "Solo el merch tiene talles. Para una tapa variante, cargar un producto nuevo".into(),
        ));
    }
    if blank_to_none(&original.variant).is_none() {
        return Err(Error::Invalid(
            "Primero escribir el talle de este artículo en Variante y guardarlo".into(),
        ));
    }
    if sizes.is_empty() {
        return Err(Error::Invalid(
            "Escribir los talles, separados por comas".into(),
        ));
    }
    let tag_ids: Vec<i64> = tx
        .prepare(
            "SELECT pt.tag_id FROM product_tags pt
               JOIN tags t ON t.id = pt.tag_id JOIN tag_groups g ON g.id = t.group_id
              WHERE pt.product_id = ?1 AND g.key IN ('category', 'brand', 'character')
              ORDER BY pt.tag_id",
        )?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let cost_cents: i64 =
        tx.query_row("SELECT cost_cents FROM products WHERE id = ?1", [id], |r| {
            r.get(0)
        })?;
    let mut loaded = Vec::with_capacity(sizes.len());
    for size in sizes {
        if size.variant.trim().is_empty() {
            return Err(Error::Invalid(
                "Hay un talle vacío en la lista. Borrar la coma que sobra".into(),
            ));
        }
        loaded.push(insert_or_reactivate(
            &tx,
            &NewProduct {
                fields: Fields {
                    kind: Kind::Other,
                    title: original.title.clone(),
                    variant: Some(size.variant.clone()),
                    price_cents: original.price_cents,
                    cost_cents,
                    tag_ids: tag_ids.clone(),
                    ..Fields::default()
                },
                initial_stock: size.initial_stock,
            },
        )?);
    }
    tx.commit()?;
    loaded
        .into_iter()
        .map(|(id, reactivated)| {
            Ok(Loaded {
                product: get(conn, id)?,
                reactivated,
            })
        })
        .collect()
}

fn ensure_publisher(conn: &Connection, name: &str) -> Result<i64> {
    conn.execute(
        "INSERT INTO publishers (name) VALUES (?1) ON CONFLICT DO NOTHING",
        [name],
    )?;
    Ok(
        conn.query_row("SELECT id FROM publishers WHERE name = ?1", [name], |r| {
            r.get(0)
        })?,
    )
}

/// The end of the "shared code" message. The UI looks for it to offer "save anyway".
const SHARED_CODE: &str = "ya usa este código";

/// Refuse a code another product has, inactive ones too, unless this product already had it (catalog rule 3).
fn check_not_shared(conn: &Connection, id: i64, code: &str) -> Result<()> {
    let other: Option<(String, bool)> = conn
        .query_row(
            "SELECT title, active FROM products
              WHERE id <> ?1 AND (isbn = ?2 OR barcode = ?2)
                AND NOT EXISTS (SELECT 1 FROM products
                                 WHERE id = ?1 AND (isbn = ?2 OR barcode = ?2))
              ORDER BY active DESC LIMIT 1",
            params![id, code],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match other {
        Some((title, active)) => Err(Error::Invalid(format!(
            "\"{title}\"{} {SHARED_CODE}",
            if active { "" } else { ", desactivado," }
        ))),
        None => Ok(()),
    }
}

/// Active products with exactly this ISBN or barcode (scanner input). Usually one; variant
/// covers and reprints can share a code, so the seller picks.
pub fn find_by_code(conn: &Connection, code: &str) -> Result<Vec<Product>> {
    let code = clean_code(code);
    if code.is_empty() {
        return Ok(vec![]);
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM {FROM}
          WHERE p.active = 1 AND (p.isbn = ?1 OR p.barcode = ?1 OR p.sku = ?1)
          ORDER BY p.title COLLATE NOCASE, p.id"
    ))?;
    let rows = stmt.query_map([code], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, id: i64) -> Result<Product> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM {FROM} WHERE p.id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or(Error::NotFound)
}

pub fn detail(conn: &Connection, id: i64) -> Result<Detail> {
    let product = get(conn, id)?;
    let contributors = contributors::for_product(conn, id)?;
    let tag_ids = tags::for_product(conn, id)?;
    Ok(conn.query_row(
        "SELECT series_total, format, pages, release_date, cost_cents FROM products WHERE id = ?1",
        [id],
        |r| {
            Ok(Detail {
                product,
                series_total: r.get(0)?,
                format: r.get(1)?,
                pages: r.get(2)?,
                release_date: r.get(3)?,
                cost_cents: r.get(4)?,
                contributors,
                tag_ids,
            })
        },
    )?)
}

/// Extra filters for the catalog, e.g. "every Planeta comic that costs 11000".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub kind: Option<Kind>,
    pub price_cents: Option<i64>,
    pub publisher_id: Option<i64>,
    pub series: Option<String>,
    /// Products must have all of these tags.
    pub tag_ids: Vec<i64>,
    /// Only the inactive products, instead of only the active ones (catalog rule 30).
    pub inactive: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub items: Vec<Product>,
    /// How many match in all, which can be more than `items`.
    pub total: i64,
}

const MATCHES: &str = "p.active = :active
    AND (:q = '' OR p.title LIKE :like ESCAPE '\\' OR p.authors LIKE :like ESCAPE '\\'
         OR p.series LIKE :like ESCAPE '\\' OR p.isbn = :code OR p.barcode = :code
         OR p.sku = :code)
    AND (:kind IS NULL OR p.kind = :kind)
    AND (:price IS NULL OR p.price_cents = :price)
    AND (:publisher IS NULL OR p.publisher_id = :publisher)
    AND (:series IS NULL OR p.series = :series COLLATE NOCASE)
    AND NOT EXISTS (
        SELECT 1 FROM json_each(:tags) wanted
         WHERE NOT EXISTS (SELECT 1 FROM product_tags pt
                            WHERE pt.product_id = p.id AND pt.tag_id = wanted.value))";

/// Run `sql` with the parameters of `MATCHES` and collect one value per row.
fn select_matches<T>(
    conn: &Connection,
    sql: &str,
    query: &str,
    filter: &Filter,
    row: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let q = query.trim();
    let like = format!(
        "%{}%",
        q.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let tags = format!(
        "[{}]",
        filter
            .tag_ids
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(
        named_params! {
            ":q": q,
            ":like": like,
            ":code": clean_code(q),
            ":kind": filter.kind.map(Kind::as_str),
            ":price": filter.price_cents,
            ":publisher": filter.publisher_id,
            ":series": blank_to_none(&filter.series),
            ":tags": tags,
            ":active": !filter.inactive,
        },
        row,
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Search products (active ones, unless the filter asks for the inactive) by title, author, series, ISBN, barcode or internal code, plus filters.
/// An exact code match (a scanner read or a typed internal code) comes first, then by series and number,
/// so volume 2 comes before volume 10.
pub fn search(conn: &Connection, query: &str, filter: &Filter, limit: u32) -> Result<Page> {
    let total = select_matches(
        conn,
        &format!("SELECT COUNT(*) FROM products p WHERE {MATCHES}"),
        query,
        filter,
        |r| r.get(0),
    )?[0];
    let items = select_matches(
        conn,
        &format!(
            "SELECT {COLUMNS} FROM {FROM} WHERE {MATCHES}
              ORDER BY (p.isbn IS :code OR p.barcode IS :code OR p.sku IS :code) DESC,
                       COALESCE(p.series, p.title) COLLATE NOCASE,
                       CAST(COALESCE(p.issue_number, p.volume) AS INTEGER),
                       p.title COLLATE NOCASE, p.id
              LIMIT {limit}"
        ),
        query,
        filter,
        from_row,
    )?;
    Ok(Page { items, total })
}

/// The ids of every match, with no limit. Bulk changes use this so that "pick all" never
/// leaves out products that didn't fit in the list on screen.
pub fn matching_ids(conn: &Connection, query: &str, filter: &Filter) -> Result<Vec<i64>> {
    select_matches(
        conn,
        &format!("SELECT p.id FROM products p WHERE {MATCHES} ORDER BY p.id"),
        query,
        filter,
        |r| r.get(0),
    )
}

#[derive(Debug, Clone, Serialize)]
pub struct Publisher {
    pub id: i64,
    pub name: String,
}

/// Values the filters and the edit form offer.
#[derive(Debug, Clone, Serialize)]
pub struct Options {
    pub publishers: Vec<Publisher>,
    pub series: Vec<String>,
    pub tag_groups: Vec<tags::TagGroup>,
}

pub fn options(conn: &Connection) -> Result<Options> {
    let publishers = conn
        .prepare("SELECT id, name FROM publishers ORDER BY name")?
        .query_map([], |r| {
            Ok(Publisher {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let series = conn
        .prepare(
            "SELECT MIN(series) FROM products WHERE active = 1 AND series IS NOT NULL
              GROUP BY series COLLATE NOCASE ORDER BY series COLLATE NOCASE",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Options {
        publishers,
        series,
        tag_groups: tags::list(conn)?,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::contributors::Role;
    use crate::open_in_memory;

    pub(crate) fn comic(title: &str, issue: &str, price: i64, stock: i64) -> NewProduct {
        NewProduct {
            fields: Fields {
                kind: Kind::Comic,
                title: title.into(),
                contributors: vec![Contributor {
                    name: "Alan Moore".into(),
                    role: Role::Writer,
                }],
                series: Some(title.into()),
                issue_number: Some(issue.into()),
                price_cents: price,
                ..Fields::default()
            },
            initial_stock: stock,
        }
    }

    fn titles(page: &Page) -> Vec<&str> {
        page.items.iter().map(|p| p.title.as_str()).collect()
    }

    #[test]
    fn every_new_product_gets_the_next_internal_code() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 399, 1)).unwrap();
        let b = create(&conn, &comic("Saga", "2", 399, 1)).unwrap();
        assert_eq!(a.sku.as_deref(), Some("1"));
        assert_eq!(b.sku.as_deref(), Some("2"));
        // A clerk types it to find the product, on the sale screen or in search.
        assert_eq!(find_by_code(&conn, "2").unwrap()[0].id, b.id);
        create(&conn, &comic("2 + 2", "1", 399, 1)).unwrap();
        let found = search(&conn, "2", &Filter::default(), 10).unwrap();
        assert_eq!(found.items[0].id, b.id, "the exact code comes first");
        // Editing keeps it.
        let edited = update(&conn, a.id, &comic("Saga", "1", 499, 0).fields).unwrap();
        assert_eq!(edited.sku.as_deref(), Some("1"));
        // The next one follows the highest number, even after gaps.
        conn.execute("UPDATE products SET sku = '41' WHERE id = ?1", [b.id])
            .unwrap();
        let c = create(&conn, &comic("Saga", "3", 399, 1)).unwrap();
        assert_eq!(c.sku.as_deref(), Some("42"));
    }

    #[test]
    fn the_cost_is_kept_in_the_form_for_every_kind_and_never_negative() {
        let conn = open_in_memory().unwrap();
        let mut saga = comic("Saga", "1", 160_000, 1);
        saga.fields.cost_cents = 100_000;
        let p = create(&conn, &saga).unwrap();
        assert_eq!(detail(&conn, p.id).unwrap().cost_cents, 100_000);

        // An update sends every field: 0 is "no cost" (rule 12).
        saga.fields.cost_cents = 0;
        update(&conn, p.id, &saga.fields).unwrap();
        assert_eq!(detail(&conn, p.id).unwrap().cost_cents, 0);

        saga.fields.cost_cents = -1;
        let error = update(&conn, p.id, &saga.fields).unwrap_err().to_string();
        assert!(error.contains("costo"), "{error}");

        // Merch too.
        let mut cup = tshirt(&conn, Some("S"));
        cup.fields.cost_cents = 50_000;
        let cup = create(&conn, &cup).unwrap();
        assert_eq!(detail(&conn, cup.id).unwrap().cost_cents, 50_000);
    }

    #[test]
    fn the_old_internal_code_can_be_typed_in_and_never_repeats() {
        let conn = open_in_memory().unwrap();
        let mut old = comic("Saga", "1", 399, 1);
        old.fields.sku = Some(" 45213 ".into());
        let a = create(&conn, &old).unwrap();
        assert_eq!(a.sku.as_deref(), Some("45213"));
        assert_eq!(find_by_code(&conn, "45213").unwrap()[0].id, a.id);
        // The next automatic one follows the highest.
        let b = create(&conn, &comic("Saga", "2", 399, 1)).unwrap();
        assert_eq!(b.sku.as_deref(), Some("45214"));

        // Only digits, and never one another product has.
        old.fields.sku = Some("A-12".into());
        let error = create(&conn, &old).unwrap_err().to_string();
        assert!(error.contains("solo números"), "{error}");
        old.fields.sku = Some("45214".into());
        let error = create(&conn, &old).unwrap_err().to_string();
        assert!(error.contains("ya lo tiene"), "{error}");

        // Leading zeros go away, so "045214" is the same code. Six digits at most, and never 0.
        old.fields.sku = Some("045214".into());
        assert!(create(&conn, &old).is_err());
        old.fields.sku = Some("0099".into());
        assert_eq!(create(&conn, &old).unwrap().sku.as_deref(), Some("99"));
        old.fields.sku = Some("1234567".into());
        let error = create(&conn, &old).unwrap_err().to_string();
        assert!(error.contains("6 números"), "{error}");
        old.fields.sku = Some("000".into());
        assert!(create(&conn, &old).is_err());
        old.fields.sku = Some("999999".into());
        create(&conn, &old).unwrap();
        let next = create(&conn, &comic("Saga", "3", 399, 1)).unwrap();
        assert_eq!(next.sku.as_deref(), Some("1000000"));
        // That longer automatic code doesn't block editing the product.
        let mut keep = comic("Saga", "3", 450, 0).fields;
        keep.sku = next.sku.clone();
        assert_eq!(update(&conn, next.id, &keep).unwrap().price_cents, 450);

        // Left empty when editing, it stays; typed in, it changes.
        let mut edit = comic("Saga", "2", 499, 0).fields;
        assert_eq!(
            update(&conn, b.id, &edit).unwrap().sku.as_deref(),
            Some("45214")
        );
        edit.sku = Some("45213".into());
        assert!(update(&conn, b.id, &edit).is_err());
        edit.sku = Some("45214".into());
        update(&conn, b.id, &edit).unwrap(); // its own code again is fine
        edit.sku = Some("777".into());
        assert_eq!(
            update(&conn, b.id, &edit).unwrap().sku.as_deref(),
            Some("777")
        );
    }

    #[test]
    fn merch_has_no_isbn_no_preorder_and_books_dont_turn_into_merch() {
        let conn = open_in_memory().unwrap();
        let category = tags::ensure(&conn, "category", "Taza").unwrap();
        let mut cup = comic("Taza", "", 900_000, 1);
        cup.fields.kind = Kind::Other;
        cup.fields.tag_ids = vec![category];
        cup.fields.isbn = Some("9789877245585".into());
        assert!(
            create(&conn, &cup)
                .unwrap_err()
                .to_string()
                .contains("ISBN")
        );
        cup.fields.isbn = None;
        cup.fields.barcode = Some("7791234567890".into());
        let error = create(&conn, &cup).unwrap_err().to_string();
        assert!(error.contains("código de barras"), "{error}");
        cup.fields.barcode = None;
        cup.fields.is_preorder = true;
        assert!(
            create(&conn, &cup)
                .unwrap_err()
                .to_string()
                .contains("preventa")
        );
        cup.fields.is_preorder = false;
        create(&conn, &cup).unwrap();

        let book = create(&conn, &comic("Saga", "1", 399, 1)).unwrap();
        let fields = Fields {
            isbn: None,
            ..cup.fields.clone()
        };
        let error = update(&conn, book.id, &fields).unwrap_err().to_string();
        assert!(error.contains("no puede pasar a merch"), "{error}");
        assert_eq!(get(&conn, book.id).unwrap().kind, Kind::Comic);
    }

    fn tshirt(conn: &Connection, size: Option<&str>) -> NewProduct {
        let category = tags::ensure(conn, "category", "Remera").unwrap();
        let brand = tags::ensure(conn, "brand", "DC").unwrap();
        let character = tags::ensure(conn, "character", "Batman").unwrap();
        NewProduct {
            fields: Fields {
                kind: Kind::Other,
                title: "Remera Batman".into(),
                variant: size.map(Into::into),
                price_cents: 2_500_000,
                tag_ids: vec![category, brand, character],
                ..Fields::default()
            },
            initial_stock: 2,
        }
    }

    fn sizes(list: &[(&str, i64)]) -> Vec<NewSize> {
        list.iter()
            .map(|(v, n)| NewSize {
                variant: (*v).into(),
                initial_stock: *n,
            })
            .collect()
    }

    #[test]
    fn add_sizes_copies_the_original_and_each_size_has_its_own_code_and_stock() {
        let conn = open_in_memory().unwrap();
        let s = create(&conn, &tshirt(&conn, Some("S"))).unwrap();
        conn.execute(
            "UPDATE products SET cost_cents = 1200000 WHERE id = ?1",
            [s.id],
        )
        .unwrap();
        // A tag outside the merch groups isn't copied (rule 17).
        let genre = tags::ensure(&conn, "genre", "Acción").unwrap();
        conn.execute(
            "INSERT INTO product_tags (product_id, tag_id) VALUES (?1, ?2)",
            [s.id, genre],
        )
        .unwrap();

        let added = add_sizes(&conn, s.id, &sizes(&[("M", 3), ("L", 0)])).unwrap();
        assert_eq!(added.len(), 2);
        for (loaded, (size, stock)) in added.iter().zip([("M", 3), ("L", 0)]) {
            assert!(!loaded.reactivated);
            let p = &loaded.product;
            assert_eq!(p.title, "Remera Batman");
            assert_eq!(p.kind, Kind::Other);
            assert_eq!(p.variant.as_deref(), Some(size));
            assert_eq!(p.stock_qty, stock);
            assert_eq!(p.price_cents, 2_500_000);
            assert_ne!(p.sku, s.sku);
            let cost: i64 = conn
                .query_row(
                    "SELECT cost_cents FROM products WHERE id = ?1",
                    [p.id],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(cost, 1_200_000);
            let mut want = tags::for_product(&conn, s.id).unwrap();
            want.retain(|&t| t != genre);
            assert_eq!(tags::for_product(&conn, p.id).unwrap(), want);
        }
        assert_ne!(added[0].product.sku, added[1].product.sku);

        // Each one is edited on its own after that.
        let mut m = tshirt(&conn, Some("M")).fields;
        m.price_cents = 2_800_000;
        update(&conn, added[0].product.id, &m).unwrap();
        assert_eq!(get(&conn, s.id).unwrap().price_cents, 2_500_000);

        // Listed together, in the order they were created (rule 20).
        create(&conn, &comic("Remera de papel", "1", 100, 0)).unwrap();
        let found = search(&conn, "remera batman", &Filter::default(), 10).unwrap();
        let listed: Vec<_> = found.items.iter().map(|p| p.variant.as_deref()).collect();
        assert_eq!(listed, [Some("S"), Some("M"), Some("L")]);
    }

    #[test]
    fn add_sizes_needs_merch_with_a_size_and_a_list() {
        let conn = open_in_memory().unwrap();
        let bare = create(&conn, &tshirt(&conn, None)).unwrap();
        let error = add_sizes(&conn, bare.id, &sizes(&[("M", 0)]))
            .unwrap_err()
            .to_string();
        assert!(error.contains("Primero escribir el talle"), "{error}");

        let s = create(&conn, &tshirt(&conn, Some("S"))).unwrap();
        let error = add_sizes(&conn, s.id, &[]).unwrap_err().to_string();
        assert!(error.contains("separados por comas"), "{error}");

        let mut book = comic("Saga", "1", 100, 0);
        book.fields.variant = Some("Tapa B".into());
        let book = create(&conn, &book).unwrap();
        let error = add_sizes(&conn, book.id, &sizes(&[("Tapa C", 0)]))
            .unwrap_err()
            .to_string();
        assert!(error.contains("Solo el merch"), "{error}");

        let before: i64 = conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .unwrap();
        assert!(add_sizes(&conn, s.id, &sizes(&[("M", 0), ("  ", 0)])).is_err());
        assert!(add_sizes(&conn, s.id, &sizes(&[("M", -1)])).is_err());
        let after: i64 = conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn a_size_repeats_never_within_the_same_merch_title() {
        let conn = open_in_memory().unwrap();
        let s = create(&conn, &tshirt(&conn, Some("S"))).unwrap();
        let before: i64 = conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .unwrap();

        // In the list itself, or against one that exists, case ignored: none is created.
        let error = add_sizes(&conn, s.id, &sizes(&[("M", 1), ("m", 1)]))
            .unwrap_err()
            .to_string();
        assert!(error.contains("talle m"), "{error}");
        assert!(add_sizes(&conn, s.id, &sizes(&[("M", 1), ("s", 1)])).is_err());
        let after: i64 = conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, after, "nothing is created when one size fails");

        // Case is ignored beyond ASCII too.
        let mut unique = tshirt(&conn, Some("Única"));
        unique.fields.title = "Gorra Ñandú".into();
        create(&conn, &unique).unwrap();
        unique.fields.title = "GORRA ÑANDÚ".into();
        unique.fields.variant = Some("ÚNICA".into());
        assert!(create(&conn, &unique).is_err());

        // The form refuses it too, on create and on edit.
        assert!(create(&conn, &tshirt(&conn, Some(" s "))).is_err());
        let m = create(&conn, &tshirt(&conn, Some("M"))).unwrap();
        assert!(update(&conn, m.id, &tshirt(&conn, Some("S")).fields).is_err());
        // Saving a product again with its own size is fine.
        update(&conn, s.id, &tshirt(&conn, Some("S")).fields).unwrap();

        // Inactive products count too.
        set_active(&conn, m.id, false).unwrap();
        let error = update(&conn, s.id, &tshirt(&conn, Some("m")).fields)
            .unwrap_err()
            .to_string();
        assert!(error.contains("desactivado (código interno"), "{error}");

        // Another title, or a book, can use the same size.
        let mut cup = tshirt(&conn, Some("S"));
        cup.fields.title = "Remera Superman".into();
        create(&conn, &cup).unwrap();
        let mut a = comic("Remera Batman", "1", 100, 0);
        a.fields.variant = Some("S".into());
        create(&conn, &a).unwrap();
        create(&conn, &a).unwrap();
    }

    #[test]
    fn an_inactive_product_is_hidden_and_keeps_everything() {
        let conn = open_in_memory().unwrap();
        let a = create(&conn, &comic("Saga", "1", 399, 3)).unwrap();
        let b = create(&conn, &comic("Saga", "2", 399, 1)).unwrap();
        let inactive = Filter {
            inactive: true,
            ..Filter::default()
        };

        // With stock too (rule 28).
        let off = set_active(&conn, a.id, false).unwrap();
        assert!(!off.active);
        assert_eq!((off.stock_qty, off.sku.clone()), (3, a.sku.clone()));
        let code = a.sku.as_deref().unwrap();
        assert!(find_by_code(&conn, code).unwrap().is_empty());
        assert_eq!(
            matching_ids(&conn, "saga", &Filter::default()).unwrap(),
            [b.id]
        );
        assert_eq!(matching_ids(&conn, "saga", &inactive).unwrap(), [a.id]);
        // Its code is still taken, and the message says by an inactive one.
        let mut other = comic("Akira", "1", 399, 0);
        other.fields.sku = a.sku.clone();
        let error = create(&conn, &other).unwrap_err().to_string();
        assert!(error.contains("desactivado"), "{error}");

        let on = set_active(&conn, a.id, true).unwrap();
        assert!(on.active);
        assert_eq!((on.stock_qty, on.price_cents), (3, 399));
        assert_eq!(find_by_code(&conn, code).unwrap()[0].id, a.id);
        assert_eq!(search(&conn, "", &inactive, 10).unwrap().total, 0);
        assert!(matches!(
            set_active(&conn, 999, false),
            Err(Error::NotFound)
        ));
    }

    #[test]
    fn loading_an_inactive_size_brings_it_back() {
        let conn = open_in_memory().unwrap();
        let old = create(&conn, &tshirt(&conn, Some("M"))).unwrap();
        set_active(&conn, old.id, false).unwrap();

        let mut again = tshirt(&conn, Some(" m "));
        again.fields.title = "REMERA BATMAN".into();
        again.fields.sku = Some("777".into());
        again.fields.price_cents = 3_000_000;
        again.fields.cost_cents = 1_500_000;
        again.fields.tag_ids = vec![tags::ensure(&conn, "category", "Ropa").unwrap()];
        again.initial_stock = 5;

        // The usual checks still hold, and a refused one stays inactive.
        let mut bad = again.clone();
        bad.fields.tag_ids = vec![];
        assert!(load(&conn, &bad).is_err());
        bad = again.clone();
        bad.fields.cost_cents = -1;
        assert!(load(&conn, &bad).is_err());
        assert!(!get(&conn, old.id).unwrap().active);

        let back = load(&conn, &again).unwrap();
        assert!(back.reactivated);
        let p = &back.product;
        assert_eq!((p.id, p.sku.clone(), p.active), (old.id, old.sku, true));
        assert_eq!(p.title, "Remera Batman");
        assert_eq!((p.price_cents, p.stock_qty), (3_000_000, 2 + 5));
        let d = detail(&conn, old.id).unwrap();
        assert_eq!(d.cost_cents, 1_500_000);
        assert_eq!(d.tag_ids, again.fields.tag_ids);
        let count = |sql: &str| -> i64 { conn.query_row(sql, [old.id], |r| r.get(0)).unwrap() };
        assert_eq!(
            count("SELECT COUNT(*) FROM stock_movements WHERE product_id = ?1"),
            2
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM price_changes WHERE product_id = ?1"),
            1
        );

        // Now that it is active, the same size is refused again.
        assert!(load(&conn, &again).is_err());
    }

    #[test]
    fn add_sizes_brings_back_an_inactive_size() {
        let conn = open_in_memory().unwrap();
        let s = create(&conn, &tshirt(&conn, Some("S"))).unwrap();
        let m = create(&conn, &tshirt(&conn, Some("M"))).unwrap();
        set_active(&conn, m.id, false).unwrap();

        // All or none: the repeated size leaves the old one inactive.
        assert!(add_sizes(&conn, s.id, &sizes(&[("M", 1), ("S", 1)])).is_err());
        assert!(!get(&conn, m.id).unwrap().active);
        assert_eq!(get(&conn, m.id).unwrap().stock_qty, 2);

        let added = add_sizes(&conn, s.id, &sizes(&[("m", 1), ("L", 1)])).unwrap();
        let got: Vec<_> = added
            .iter()
            .map(|l| (l.reactivated, l.product.stock_qty))
            .collect();
        assert_eq!(got, [(true, 3), (false, 1)]);
        assert_eq!(added[0].product.id, m.id);
    }

    #[test]
    fn merch_needs_a_category() {
        let conn = open_in_memory().unwrap();
        let mut cup = comic("Taza Batman", "", 900_000, 2);
        cup.fields.kind = Kind::Other;
        let error = create(&conn, &cup).unwrap_err().to_string();
        assert!(error.contains("categoría"), "{error}");

        let brand = tags::ensure(&conn, "brand", "DC").unwrap();
        cup.fields.tag_ids = vec![brand];
        assert!(create(&conn, &cup).is_err()); // a brand isn't a category
        let category = tags::ensure(&conn, "category", "Taza").unwrap();
        cup.fields.tag_ids = vec![brand, category];
        let p = create(&conn, &cup).unwrap();
        assert_eq!(p.kind, Kind::Other);

        // Taking the category away later isn't allowed either.
        let fields = Fields {
            tag_ids: vec![brand],
            ..cup.fields.clone()
        };
        assert!(update(&conn, p.id, &fields).is_err());
    }

    #[test]
    fn an_inactive_category_stays_on_its_products_but_new_ones_cant_take_it() {
        let conn = open_in_memory().unwrap();
        let shirt = tshirt(&conn, Some("S"));
        let p = create(&conn, &shirt).unwrap();
        let shirts = shirt.fields.tag_ids[0];
        tags::set_category_active(&conn, shirts, false).unwrap();

        let mut other = shirt.clone();
        other.fields.title = "Remera Robin".into();
        let error = create(&conn, &other).unwrap_err().to_string();
        assert!(error.contains("dada de baja"), "{error}");

        // The one that has it can still be edited, filtered by it and get more sizes (rule 17).
        let mut fields = shirt.fields.clone();
        fields.price_cents = 2_600_000;
        assert_eq!(update(&conn, p.id, &fields).unwrap().price_cents, 2_600_000);
        add_sizes(&conn, p.id, &sizes(&[("M", 0)])).unwrap();
        let filter = Filter {
            tag_ids: vec![shirts],
            ..Filter::default()
        };
        assert_eq!(matching_ids(&conn, "", &filter).unwrap().len(), 2);

        // Once it takes another category, it can't go back.
        let cups = tags::ensure(&conn, "category", "Taza").unwrap();
        fields.tag_ids = vec![cups];
        update(&conn, p.id, &fields).unwrap();
        fields.tag_ids = vec![shirts];
        assert!(update(&conn, p.id, &fields).is_err());
        tags::set_category_active(&conn, shirts, true).unwrap();
        update(&conn, p.id, &fields).unwrap();
    }

    #[test]
    fn creates_with_initial_stock_as_a_movement() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Watchmen", "1", 499, 3)).unwrap();
        assert_eq!(p.stock_qty, 3);
        let moves: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM stock_movements WHERE product_id = ?1",
                [p.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(moves, 1);
    }

    #[test]
    fn rejects_blank_title_and_negative_price() {
        let conn = open_in_memory().unwrap();
        assert!(matches!(
            create(&conn, &comic("  ", "1", 100, 0)),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            create(&conn, &comic("X", "1", -1, 0)),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn shared_codes_need_permission_and_a_scan_finds_them_all() {
        let conn = open_in_memory().unwrap();
        let mut a = comic("Spider-Man #1", "1", 100, 0);
        a.fields.barcode = Some("7503058808770".into());
        let a_id = create(&conn, &a).unwrap().id;
        let mut b = comic("Spider-Man #1 Variant 2", "1", 100, 0);
        b.fields.isbn = Some("7503058808770".into());
        let err = create(&conn, &b).unwrap_err().to_string();
        assert_eq!(err, format!("\"Spider-Man #1\" {SHARED_CODE}"));
        // An inactive product still has its code.
        set_active(&conn, a_id, false).unwrap();
        let err = create(&conn, &b).unwrap_err().to_string();
        assert_eq!(
            err,
            format!("\"Spider-Man #1\", desactivado, {SHARED_CODE}")
        );
        set_active(&conn, a_id, true).unwrap();

        b.fields.allow_shared_code = true;
        let b_id = create(&conn, &b).unwrap().id;
        assert_eq!(find_by_code(&conn, "7503058808770").unwrap().len(), 2);

        // Editing it later doesn't ask again.
        b.fields.allow_shared_code = false;
        b.fields.price_cents = 200;
        assert_eq!(update(&conn, b_id, &b.fields).unwrap().price_cents, 200);
    }

    #[test]
    fn codes_ignore_hyphens_and_refuse_spreadsheet_damage() {
        let conn = open_in_memory().unwrap();
        let mut a = comic("A", "1", 100, 0);
        a.fields.isbn = Some(" 978-987-724-558-5 ".into());
        assert_eq!(
            create(&conn, &a).unwrap().isbn.as_deref(),
            Some("9789877245585")
        );
        assert_eq!(find_by_code(&conn, "9789877245585").unwrap().len(), 1);
        assert_eq!(find_by_code(&conn, "978-987-724-558-5").unwrap().len(), 1);
        assert!(find_by_code(&conn, " ").unwrap().is_empty());
        // Store codes that aren't numbers keep their hyphens.
        assert_eq!(clean_code(" AB-12 "), "AB-12");
        // This one has a valid check digit and is still damaged.
        a.fields.isbn = Some("9789500000000".into());
        assert!(matches!(create(&conn, &a), Err(Error::Invalid(_))));
    }

    #[test]
    fn search_finds_by_text_and_puts_exact_code_first() {
        let conn = open_in_memory().unwrap();
        let all = Filter::default();
        create(&conn, &comic("Saga", "1", 399, 1)).unwrap();
        let mut b = comic("Saga Deluxe", "1", 4999, 1);
        b.fields.barcode = Some("12345".into());
        create(&conn, &b).unwrap();
        create(&conn, &comic("Sandman", "1", 299, 1)).unwrap();

        assert_eq!(search(&conn, "saga", &all, 50).unwrap().total, 2);
        let hits = search(&conn, "12345", &all, 50).unwrap();
        assert_eq!(titles(&hits), ["Saga Deluxe"]);
        assert_eq!(search(&conn, "", &all, 50).unwrap().total, 3);
        assert_eq!(search(&conn, "100%", &all, 50).unwrap().total, 0);
    }

    #[test]
    fn volumes_sort_as_numbers_and_the_limit_keeps_the_real_total() {
        let conn = open_in_memory().unwrap();
        for n in ["10", "2", "1"] {
            let mut p = comic(&format!("Akira Vol. {n}"), "", 100, 0);
            p.fields.series = Some("Akira".into());
            p.fields.volume = Some(n.into());
            create(&conn, &p).unwrap();
        }
        let all = Filter::default();
        let page = search(&conn, "", &all, 2).unwrap();
        assert_eq!(titles(&page), ["Akira Vol. 1", "Akira Vol. 2"]);
        assert_eq!(page.total, 3);
        assert_eq!(matching_ids(&conn, "", &all).unwrap().len(), 3);
    }

    #[test]
    fn update_replaces_every_field_and_keeps_stock() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 399, 4)).unwrap();
        let tag = tags::ensure(&conn, "genre", "Sci-fi").unwrap();
        let fields = Fields {
            kind: Kind::Comic,
            title: "Saga Vol. 1".into(),
            barcode: Some("777".into()),
            contributors: vec![
                Contributor {
                    name: "Fiona Staples".into(),
                    role: Role::Artist,
                },
                Contributor {
                    name: "Fiona Staples".into(),
                    role: Role::Cover,
                },
                Contributor {
                    name: " ".into(),
                    role: Role::Writer,
                },
            ],
            publisher: Some("Image".into()),
            volume: Some("1".into()),
            edition: Some("Deluxe".into()),
            pages: Some(160),
            release_date: Some("2027-03-01".into()),
            is_preorder: true,
            price_cents: 1299,
            tag_ids: vec![tag, tag],
            ..Fields::default()
        };
        update(&conn, p.id, &fields).unwrap();
        let d = detail(&conn, p.id).unwrap();
        assert_eq!((d.product.price_cents, d.product.stock_qty), (1299, 4));
        assert_eq!(d.product.publisher.as_deref(), Some("Image"));
        assert_eq!(d.product.authors.as_deref(), Some("Fiona Staples"));
        assert_eq!(d.product.series, None);
        assert_eq!(d.contributors, fields.contributors[..2]);
        assert_eq!(d.tag_ids, [tag]);
        assert!(d.product.is_preorder);
        assert_eq!(d.release_date.as_deref(), Some("2027-03-01"));
        assert!(matches!(update(&conn, 99, &fields), Err(Error::NotFound)));
    }

    #[test]
    fn a_refused_edit_changes_nothing() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 399, 0)).unwrap();
        for (date, pages) in [
            (Some("01/03/2027"), None),
            (Some("2027-02-30"), None),
            (None, Some(0)),
        ] {
            let bad = Fields {
                title: "X".into(),
                release_date: date.map(Into::into),
                pages,
                ..Fields::default()
            };
            assert!(matches!(update(&conn, p.id, &bad), Err(Error::Invalid(_))));
        }
        // An unknown tag fails at the very end, after the product row was written.
        let bad = Fields {
            title: "X".into(),
            tag_ids: vec![999],
            ..Fields::default()
        };
        assert!(update(&conn, p.id, &bad).is_err());
        let d = detail(&conn, p.id).unwrap();
        assert_eq!(d.product.title, "Saga");
        assert_eq!(d.contributors.len(), 1);
    }

    #[test]
    fn filters_combine() {
        let conn = open_in_memory().unwrap();
        let dc = tags::ensure(&conn, "brand", "DC").unwrap();
        let batman = tags::ensure(&conn, "character", "Batman").unwrap();
        for (title, price, publisher, tag_ids) in [
            ("Batman", 499, "Ovni", vec![dc, batman]),
            ("Flash", 499, "Ovni", vec![dc]),
            ("Akira", 599, "Planeta", vec![]),
        ] {
            let mut p = comic(title, "1", price, 0);
            p.fields.publisher = Some(publisher.into());
            p.fields.tag_ids = tag_ids;
            create(&conn, &p).unwrap();
        }
        let o = options(&conn).unwrap();
        assert_eq!(o.series, ["Akira", "Batman", "Flash"]);
        let count = |f: Filter| search(&conn, "", &f, 50).unwrap().total;
        let none = Filter::default;
        assert_eq!(
            count(Filter {
                kind: Some(Kind::Book),
                ..none()
            }),
            0
        );
        assert_eq!(
            count(Filter {
                price_cents: Some(499),
                ..none()
            }),
            2
        );
        assert_eq!(
            count(Filter {
                publisher_id: Some(o.publishers[1].id),
                ..none()
            }),
            1
        );
        assert_eq!(
            count(Filter {
                series: Some("akira".into()),
                ..none()
            }),
            1
        );
        assert_eq!(
            count(Filter {
                tag_ids: vec![dc],
                ..none()
            }),
            2
        );
        assert_eq!(
            count(Filter {
                tag_ids: vec![dc, batman],
                ..none()
            }),
            1
        );
    }

    #[test]
    fn price_update_is_recorded_in_history() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 399, 0)).unwrap();
        let logged: i64 = conn
            .query_row("SELECT COUNT(*) FROM price_changes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(logged, 0, "the first price is not a change");
        conn.execute(
            "UPDATE products SET price_cents = 450 WHERE id = ?1",
            [p.id],
        )
        .unwrap();
        let (old, new): (i64, i64) = conn
            .query_row(
                "SELECT old_price_cents, new_price_cents FROM price_changes WHERE product_id = ?1",
                [p.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((old, new), (399, 450));
    }
}
