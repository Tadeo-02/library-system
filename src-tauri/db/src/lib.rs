//! The shop's data and its rules, in SQLite. The app and the server planned in
//! `docs/arquitectura-2-pcs.md` both use this crate, so the rules live in one place.
//! Every function takes a `&Connection` so tests can use an in-memory database.

pub mod contributors;
pub mod error;
pub mod exchanges;
pub mod handle;
pub mod mirror;
pub mod outbox;
pub mod prices;
pub mod products;
pub mod reports;
pub mod returns;
pub mod sales;
pub mod stock;
pub mod tags;

use rusqlite::Connection;
use std::path::Path;

use crate::error::{Error, Result};

/// Ordered schema migrations. The database's `user_version` is the number
/// applied so far. Only ever append to this list.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_comic_catalog.sql"),
    include_str!("../migrations/0003_spanish_names.sql"),
    include_str!("../migrations/0004_undo.sql"),
    include_str!("../migrations/0005_merch_categories.sql"),
    include_str!("../migrations/0006_internal_codes.sql"),
    include_str!("../migrations/0007_sale_request_id.sql"),
    include_str!("../migrations/0008_offline_sales.sql"),
    include_str!("../migrations/0009_local_queue.sql"),
    include_str!("../migrations/0010_purchase_cost.sql"),
    include_str!("../migrations/0011_line_discount.sql"),
    include_str!("../migrations/0012_second_payment.sql"),
    include_str!("../migrations/0013_sale_returns.sql"),
    include_str!("../migrations/0014_web_payment.sql"),
    include_str!("../migrations/0015_price_import.sql"),
    include_str!("../migrations/0016_inactive_categories.sql"),
    include_str!("../migrations/0017_exchanges.sql"),
    include_str!("../migrations/0018_sale_discount_shares.sql"),
];

/// Open (or create) the database file and bring its schema up to date.
pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    // WAL: readers don't block the writer. NORMAL sync is safe with WAL and
    // much faster on slow disks.
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    prepare(&conn)?;
    Ok(conn)
}

/// In-memory database with the full schema, for tests.
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    prepare(&conn)?;
    Ok(conn)
}

pub fn prepare(conn: &Connection) -> Result<()> {
    migrate(conn, MIGRATIONS.len())?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

/// The schema version this build of the app uses.
pub fn latest_schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
}

/// Every table with its columns, and every index, trigger and view, by name.
fn shape(conn: &Connection) -> Result<Vec<String>> {
    // Names only: SQLite versions can word the same CREATE statement differently.
    let mut stmt = conn.prepare(
        "SELECT s.type || ' ' || s.name || ' ' || s.tbl_name || ' ' ||
                coalesce((SELECT group_concat(c.name) FROM pragma_table_info(s.name) c
                           WHERE s.type = 'table'), '')
           FROM sqlite_schema s
          WHERE s.name NOT LIKE 'sqlite\\_%' ESCAPE '\\'
          ORDER BY 1",
    )?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether a database was made by this app: it has exactly what its schema version should.
pub fn is_ours(conn: &Connection) -> Result<bool> {
    let version = usize::try_from(schema_version(conn)?).unwrap_or(0);
    if version == 0 || version > MIGRATIONS.len() {
        return Ok(false);
    }
    let expected = Connection::open_in_memory()?;
    migrate(&expected, version)?;
    Ok(shape(conn)? == shape(&expected)?)
}

/// Apply migrations up to `target`. Each one runs in its own transaction, so a failed
/// migration leaves the database as it was.
fn migrate(conn: &Connection, target: usize) -> Result<()> {
    let current = usize::try_from(schema_version(conn)?).unwrap_or(0);
    if current >= target {
        return Ok(());
    }
    // Rebuilding a table other tables point to needs foreign keys off. This can't be changed
    // inside a transaction. `foreign_key_check` below does the checking instead.
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    for (i, sql) in MIGRATIONS.iter().enumerate().take(target).skip(current) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        if tx.prepare("PRAGMA foreign_key_check")?.exists([])? {
            return Err(Error::Invalid(format!(
                "migration {} would break links between records",
                i + 1
            )));
        }
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_to_latest_and_is_idempotent() {
        let conn = open_in_memory().unwrap();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
        migrate(&conn, MIGRATIONS.len()).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
    }

    #[test]
    fn knows_its_own_databases() {
        for version in 1..=MIGRATIONS.len() {
            let conn = Connection::open_in_memory().unwrap();
            migrate(&conn, version).unwrap();
            assert!(is_ours(&conn).unwrap(), "version {version}");
        }
        let conn = open_in_memory().unwrap();
        conn.execute_batch("CREATE TRIGGER extra AFTER INSERT ON sales BEGIN SELECT 1; END")
            .unwrap();
        assert!(!is_ours(&conn).unwrap());
    }

    #[test]
    fn opens_a_file_database() {
        let dir = std::env::temp_dir().join(format!("libsys-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.db");
        drop(open(&path).unwrap());
        let conn = open(&path).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.len() as i64);
        drop(conn);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn spanish_names_migration_renames_groups_and_old_notes() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn, 2).unwrap();
        conn.execute_batch(
            "INSERT INTO products (id, kind, title) VALUES (1, 'comic', 'Saga');
             INSERT INTO stock_movements (product_id, qty_delta, reason, note)
                  VALUES (1, 1, 'return', 'sale voided'), (1, 1, 'return', 'mine');",
        )
        .unwrap();
        prepare(&conn).unwrap();
        let names: Vec<_> = tags::list(&conn)
            .unwrap()
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(
            names[..7],
            [
                "Tipo",
                "Origen",
                "Marca",
                "Línea",
                "Personaje",
                "Género",
                "Edad"
            ]
        );
        let p = products::get(&conn, 1).unwrap();
        assert_eq!(p.stock_qty, 2); // renaming a note moves no stock
        let notes: Vec<_> = stock::movements(&conn, 1, 10)
            .unwrap()
            .into_iter()
            .filter_map(|m| m.note)
            .collect();
        assert!(notes.contains(&"venta anulada".into()) && notes.contains(&"mine".into()));
    }

    #[test]
    fn offline_sales_migration_keeps_movements_and_dates() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn, 7).unwrap();
        conn.execute_batch(
            "INSERT INTO products (id, kind, title) VALUES (1, 'comic', 'Saga');
             INSERT INTO stock_movements (id, product_id, qty_delta, reason) VALUES (5, 1, 4, 'initial');
             INSERT INTO stock_movements (id, product_id, qty_delta, reason, undoes)
                  VALUES (6, 1, 1, 'adjustment', NULL), (7, 1, -1, 'adjustment', 6);
             INSERT INTO sales (id, payment_method, subtotal_cents, total_cents, created_at)
                  VALUES (1, 'cash', 1, 1, '2026-01-02 03:04:05');",
        )
        .unwrap();
        prepare(&conn).unwrap();
        assert_eq!(products::get(&conn, 1).unwrap().stock_qty, 4); // copying moved no stock
        let undoes: Option<i64> = conn
            .query_row("SELECT undoes FROM stock_movements WHERE id = 7", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(undoes, Some(6));
        assert_eq!(sales::get(&conn, 1).unwrap().sold_at, "2026-01-02 03:04:05");
        // The trigger still works, the new reason is allowed, and unknown ones still aren't.
        conn.execute_batch(
            "INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (1, 2, 'auto_adjustment')",
        )
        .unwrap();
        assert_eq!(products::get(&conn, 1).unwrap().stock_qty, 6);
        assert!(
            conn.execute(
                "INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (1, 1, 'gift')",
                []
            )
            .is_err()
        );
    }

    #[test]
    fn comic_catalog_migration_keeps_existing_data() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn, 1).unwrap();
        conn.execute_batch(
            "INSERT INTO products (id, kind, isbn, barcode, title, authors, price_cents, min_stock)
                  VALUES (7, 'comic', '978-1-60706-601-9', 'AB-12', 'Saga', 'Vaughan; Staples', 399, 2);
             INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (7, 5, 'initial');
             INSERT INTO sales (id, payment_method, subtotal_cents, total_cents)
                  VALUES (1, 'cash', 399, 399);
             INSERT INTO sale_items (sale_id, product_id, title, qty, unit_price_cents, line_total_cents)
                  VALUES (1, 7, 'Saga', 1, 399, 399);
             UPDATE products SET price_cents = 450 WHERE id = 7;",
        )
        .unwrap();

        prepare(&conn).unwrap();

        let p = products::get(&conn, 7).unwrap();
        assert_eq!((p.stock_qty, p.price_cents), (5, 450));
        assert_eq!(p.authors.as_deref(), Some("Vaughan; Staples"));
        assert_eq!(p.isbn.as_deref(), Some("9781607066019"));
        assert_eq!(p.barcode.as_deref(), Some("AB-12"));
        // Both triggers still work after the rebuild.
        conn.execute_batch(
            "INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (7, -1, 'loss');
             UPDATE products SET price_cents = 500 WHERE id = 7;",
        )
        .unwrap();
        assert_eq!(products::get(&conn, 7).unwrap().stock_qty, 4);
        let changes: i64 = conn
            .query_row("SELECT COUNT(*) FROM price_changes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(changes, 2);
        // Foreign keys are enforced again, and still point at the rebuilt table.
        assert!(
            conn.execute("DELETE FROM products WHERE id = 7", [])
                .is_err()
        );
        assert!(
            conn.execute(
                "INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (99, 1, 'initial')",
                []
            )
            .is_err()
        );
    }

    #[test]
    fn web_payment_migration_keeps_sales_returns_and_links() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn, 13).unwrap();
        conn.execute_batch(
            "INSERT INTO products (id, kind, title, price_cents) VALUES (1, 'comic', 'Saga', 500);
             INSERT INTO stock_movements (product_id, qty_delta, reason) VALUES (1, 4, 'initial');
             INSERT INTO sales (id, payment_method, subtotal_cents, total_cents, request_id, sold_at,
                                second_payment_method, second_payment_cents)
                  VALUES (3, 'cash', 1000, 1000, 'r', '2026-01-02 03:04:05', 'card', 400);
             INSERT INTO sale_items (id, sale_id, product_id, title, qty, unit_price_cents, line_total_cents)
                  VALUES (8, 3, 1, 'Saga', 2, 500, 1000);
             INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id) VALUES (1, -2, 'sale', 3);
             INSERT INTO sale_returns (id, sale_id, payment_method, total_cents) VALUES (2, 3, 'card', 500);
             INSERT INTO sale_return_items (return_id, sale_item_id, qty, amount_cents) VALUES (2, 8, 1, 500);
             INSERT INTO stock_movements (product_id, qty_delta, reason, sale_id) VALUES (1, 1, 'return', 3);",
        )
        .unwrap();
        prepare(&conn).unwrap();
        let s = sales::get(&conn, 3).unwrap();
        assert_eq!(
            (s.sold_at.as_str(), s.returned_cents),
            ("2026-01-02 03:04:05", 500)
        );
        assert_eq!(s.second_payment.unwrap().cents, 400);
        assert_eq!(s.items[0].returned_qty, 1);
        assert_eq!(products::get(&conn, 1).unwrap().stock_qty, 3); // copying moved no stock
        // `web` is allowed now, never as a second method, and still not with one.
        conn.execute(
            "INSERT INTO sales (payment_method, subtotal_cents, total_cents) VALUES ('web', 5, 5)",
            [],
        )
        .unwrap();
        for bad in [
            "INSERT INTO sales (payment_method, subtotal_cents, total_cents, second_payment_method,
                                second_payment_cents) VALUES ('cash', 5, 5, 'web', 2)",
            "INSERT INTO sales (payment_method, subtotal_cents, total_cents, second_payment_method,
                                second_payment_cents) VALUES ('web', 5, 5, 'cash', 2)",
            "INSERT INTO sales (payment_method, subtotal_cents, total_cents) VALUES ('gift', 5, 5)",
        ] {
            assert!(conn.execute(bad, []).is_err(), "{bad}");
        }
        // Links still point at the rebuilt tables.
        assert!(conn.execute("DELETE FROM sales WHERE id = 3", []).is_err());
        assert!(
            conn.execute("DELETE FROM sale_returns WHERE id = 2", [])
                .is_err()
        );
    }
}
