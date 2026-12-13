use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Book,
    Comic,
    Other,
}

impl Kind {
    fn as_str(self) -> &'static str {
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

#[derive(Debug, Clone, Serialize)]
pub struct Product {
    pub id: i64,
    pub kind: Kind,
    pub isbn: Option<String>,
    pub barcode: Option<String>,
    pub title: String,
    pub authors: Option<String>,
    pub series: Option<String>,
    pub issue_number: Option<String>,
    pub price_cents: i64,
    pub stock_qty: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewProduct {
    pub kind: Kind,
    pub isbn: Option<String>,
    pub barcode: Option<String>,
    pub title: String,
    pub authors: Option<String>,
    pub series: Option<String>,
    pub issue_number: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub initial_stock: i64,
}

const COLUMNS: &str =
    "id, kind, isbn, barcode, title, authors, series, issue_number, price_cents, stock_qty";

fn from_row(r: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: r.get(0)?,
        kind: Kind::parse(&r.get::<_, String>(1)?)?,
        isbn: r.get(2)?,
        barcode: r.get(3)?,
        title: r.get(4)?,
        authors: r.get(5)?,
        series: r.get(6)?,
        issue_number: r.get(7)?,
        price_cents: r.get(8)?,
        stock_qty: r.get(9)?,
    })
}

fn blank_to_none(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

pub fn create(conn: &Connection, p: NewProduct) -> Result<Product> {
    let title = p.title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("title is required".into()));
    }
    if p.price_cents < 0 {
        return Err(Error::Invalid("price can't be negative".into()));
    }
    if p.initial_stock < 0 {
        return Err(Error::Invalid("initial stock can't be negative".into()));
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO products (kind, isbn, barcode, title, authors, series, issue_number, price_cents)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            p.kind.as_str(),
            blank_to_none(p.isbn),
            blank_to_none(p.barcode),
            title,
            blank_to_none(p.authors),
            blank_to_none(p.series),
            blank_to_none(p.issue_number),
            p.price_cents,
        ],
    )?;
    let id = tx.last_insert_rowid();
    if p.initial_stock > 0 {
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (?1, ?2, 'initial')",
            params![id, p.initial_stock],
        )?;
    }
    tx.commit()?;
    get(conn, id)
}

pub fn get(conn: &Connection, id: i64) -> Result<Product> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM products WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or(Error::NotFound)
}

/// Search active products by title, author, series, ISBN or barcode.
/// An exact ISBN/barcode match (a scanner read) comes first.
pub fn search(conn: &Connection, query: &str, limit: u32) -> Result<Vec<Product>> {
    let q = query.trim();
    let like = format!(
        "%{}%",
        q.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM products
          WHERE active = 1
            AND (?1 = '' OR title LIKE ?2 ESCAPE '\\' OR authors LIKE ?2 ESCAPE '\\'
                 OR series LIKE ?2 ESCAPE '\\' OR isbn = ?1 OR barcode = ?1)
          ORDER BY (isbn = ?1 OR barcode = ?1) DESC, title COLLATE NOCASE, series, issue_number
          LIMIT ?3"
    ))?;
    let rows = stmt.query_map(params![q, like, limit], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    fn comic(title: &str, issue: &str, price: i64, stock: i64) -> NewProduct {
        NewProduct {
            kind: Kind::Comic,
            isbn: None,
            barcode: None,
            title: title.into(),
            authors: Some("Moore, Alan".into()),
            series: Some(title.into()),
            issue_number: Some(issue.into()),
            price_cents: price,
            initial_stock: stock,
        }
    }

    #[test]
    fn creates_with_initial_stock_as_a_movement() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, comic("Watchmen", "1", 499, 3)).unwrap();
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
            create(&conn, comic("  ", "1", 100, 0)),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            create(&conn, comic("X", "1", -1, 0)),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn duplicate_isbn_is_refused() {
        let conn = open_in_memory().unwrap();
        let mut a = comic("A", "1", 100, 0);
        a.isbn = Some("9781401245252".into());
        let mut b = comic("B", "1", 100, 0);
        b.isbn = Some("9781401245252".into());
        create(&conn, a).unwrap();
        assert!(matches!(create(&conn, b), Err(Error::Db(_))));
    }

    #[test]
    fn search_finds_by_text_and_puts_exact_code_first() {
        let conn = open_in_memory().unwrap();
        create(&conn, comic("Saga", "1", 399, 1)).unwrap();
        let mut b = comic("Saga Deluxe", "1", 4999, 1);
        b.barcode = Some("12345".into());
        create(&conn, b).unwrap();
        create(&conn, comic("Sandman", "1", 299, 1)).unwrap();

        let hits = search(&conn, "saga", 50).unwrap();
        assert_eq!(hits.len(), 2);
        let hits = search(&conn, "12345", 50).unwrap();
        assert_eq!(hits[0].title, "Saga Deluxe");
        assert_eq!(search(&conn, "", 50).unwrap().len(), 3);
        assert!(search(&conn, "100%", 50).unwrap().is_empty());
    }

    #[test]
    fn price_update_is_recorded_in_history() {
        let conn = open_in_memory().unwrap();
        let p = create(&conn, comic("Saga", "1", 399, 0)).unwrap();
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
