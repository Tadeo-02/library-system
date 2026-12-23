//! Spreadsheets with the shop's data, so it can be read without this app.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rusqlite::types::ValueRef;

use crate::error::Result;

/// File name, column names and query of each sheet. Money comes as "9090,50".
const SHEETS: [(&str, &str, &str); 5] = [
    (
        "productos.csv",
        "Número;Código interno;Tipo;Título;Autores;Editorial;Serie;Número de serie;Tomo;Edición;Variante;ISBN;Código de barras;Precio;Stock",
        "SELECT p.id, p.sku, CASE p.kind WHEN 'book' THEN 'Libro' WHEN 'comic' THEN 'Cómic' ELSE 'Merch' END,
                p.title, p.authors, b.name, p.series, p.issue_number, p.volume, p.edition, p.variant,
                p.isbn, p.barcode, printf('%d,%02d', p.price_cents / 100, p.price_cents % 100), p.stock_qty
           FROM products p LEFT JOIN publishers b ON b.id = p.publisher_id
          WHERE p.active = 1 ORDER BY p.id",
    ),
    (
        "ventas.csv",
        "Venta;Fecha;Estado;Pago;Producto;Título;Cantidad;Precio unitario;Descuento del producto;Total del producto;Descuento de la venta;Total de la venta;Segundo medio de pago;Pagado con el segundo medio;Cambio de la venta",
        "SELECT s.id, datetime(coalesce(s.sold_at, s.created_at), 'localtime'),
                CASE s.status WHEN 'voided' THEN 'Anulada' ELSE 'Completada' END,
                CASE s.payment_method WHEN 'cash' THEN 'Efectivo' WHEN 'card' THEN 'Tarjeta'
                                      WHEN 'transfer' THEN 'Transferencia' WHEN 'web' THEN 'Web (ya pagado)'
                                      ELSE 'Otro' END,
                i.product_id, i.title, i.qty,
                printf('%d,%02d', i.unit_price_cents / 100, i.unit_price_cents % 100),
                printf('%d,%02d', i.discount_cents / 100, i.discount_cents % 100),
                printf('%d,%02d', i.line_total_cents / 100, i.line_total_cents % 100),
                printf('%d,%02d', s.discount_cents / 100, s.discount_cents % 100),
                printf('%d,%02d', s.total_cents / 100, s.total_cents % 100),
                CASE s.second_payment_method WHEN 'cash' THEN 'Efectivo' WHEN 'card' THEN 'Tarjeta'
                                             WHEN 'transfer' THEN 'Transferencia' WHEN 'other' THEN 'Otro' END,
                CASE WHEN s.second_payment_cents IS NOT NULL
                     THEN printf('%d,%02d', s.second_payment_cents / 100, s.second_payment_cents % 100) END,
                (SELECT r.sale_id FROM sale_returns r WHERE r.id = s.exchange_return_id)
           FROM sales s JOIN sale_items i ON i.sale_id = s.id ORDER BY s.id, i.id",
    ),
    (
        "devoluciones.csv",
        "Devolución;Fecha;Venta;Medio;Producto;Título;Cantidad;Monto devuelto",
        "SELECT r.id, datetime(r.created_at, 'localtime'), r.sale_id,
                CASE r.payment_method WHEN 'cash' THEN 'Efectivo' WHEN 'card' THEN 'Tarjeta'
                                      WHEN 'transfer' THEN 'Transferencia' WHEN 'web' THEN 'Web (ya pagado)'
                                      ELSE 'Otro' END,
                i.product_id, i.title, x.qty, printf('%d,%02d', x.amount_cents / 100, x.amount_cents % 100)
           FROM sale_returns r JOIN sale_return_items x ON x.return_id = r.id
           JOIN sale_items i ON i.id = x.sale_item_id ORDER BY r.id, x.id",
    ),
    (
        "stock.csv",
        "Movimiento;Fecha;Producto;Título;Cantidad;Motivo;Venta;Nota;Costo total",
        "SELECT m.id, datetime(m.created_at, 'localtime'), m.product_id, p.title, m.qty_delta,
                CASE m.reason WHEN 'initial' THEN 'Stock inicial' WHEN 'purchase' THEN 'Compra'
                              WHEN 'sale' THEN 'Venta' WHEN 'return' THEN 'Devolución'
                              WHEN 'loss' THEN 'Pérdida' WHEN 'auto_adjustment' THEN 'Ajuste automático'
                              ELSE 'Ajuste' END,
                m.sale_id, m.note,
                CASE WHEN m.cost_cents IS NOT NULL
                     THEN printf('%d,%02d', m.cost_cents / 100, m.cost_cents % 100) END
           FROM stock_movements m JOIN products p ON p.id = m.product_id ORDER BY m.id",
    ),
    (
        "precios.csv",
        "Fecha;Producto;Título;Precio anterior;Precio nuevo;Cambio masivo;Nota",
        "SELECT datetime(c.created_at, 'localtime'), c.product_id, p.title,
                printf('%d,%02d', c.old_price_cents / 100, c.old_price_cents % 100),
                printf('%d,%02d', c.new_price_cents / 100, c.new_price_cents % 100), c.batch_id, b.note
           FROM price_changes c JOIN products p ON p.id = c.product_id
           LEFT JOIN price_change_batches b ON b.id = c.batch_id ORDER BY c.id",
    ),
];

/// Write every sheet to a new folder inside `parent`, and return that folder.
pub fn write_all(conn: &Connection, parent: &Path) -> Result<PathBuf> {
    // One transaction, so a sale made meanwhile is in all the sheets or in none.
    let tx = conn.unchecked_transaction()?;
    let name: String = tx.query_row(
        "SELECT strftime('planillas-%Y-%m-%d_%H-%M-%S', 'now', 'localtime')",
        [],
        |r| r.get(0),
    )?;
    let dir = parent.join(name);
    fs::create_dir(&dir)?;
    for (file, header, sql) in SHEETS {
        fs::write(dir.join(file), sheet(&tx, header, sql)?)?;
    }
    Ok(dir)
}

fn sheet(conn: &Connection, header: &str, sql: &str) -> Result<String> {
    // The first character tells Excel that the text is UTF-8. `;` is what it expects in Spanish.
    let mut out = format!("\u{feff}{header}\r\n");
    let mut stmt = conn.prepare(sql)?;
    let columns = stmt.column_count();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        for i in 0..columns {
            if i > 0 {
                out.push(';');
            }
            match row.get_ref(i)? {
                ValueRef::Integer(n) => out.push_str(&n.to_string()),
                ValueRef::Text(t) => out.push_str(&cell(&String::from_utf8_lossy(t))),
                _ => {}
            }
        }
        out.push_str("\r\n");
    }
    Ok(out)
}

fn cell(text: &str) -> String {
    // A spreadsheet would run text like "+Anima" as a formula.
    let formula = text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = format!("{}{text}", if formula { "'" } else { "" });
    if text.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::contributors::{Contributor, Role};
    use crate::db::open_in_memory;
    use crate::db::products::{Fields, Kind, NewProduct, create};
    use crate::db::stock::{Reason, adjust};

    // The db crate's own test helper is not visible from here.
    fn comic(title: &str, issue: &str, price: i64, stock: i64) -> NewProduct {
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

    #[test]
    fn writes_sheets_a_spreadsheet_can_read() {
        let parent = std::env::temp_dir().join(format!("libsys-export-{}", std::process::id()));
        fs::create_dir_all(&parent).unwrap();
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("+Anima; \"uno\"", "1", 909_050, 3)).unwrap();
        adjust(
            &conn,
            p.id,
            -1,
            Reason::Loss,
            Some("rota".into()),
            None,
            None,
        )
        .unwrap();
        conn.execute("UPDATE products SET price_cents = 5", [])
            .unwrap();

        let dir = write_all(&conn, &parent).unwrap();
        let read = |f: &str| fs::read_to_string(dir.join(f)).unwrap();
        assert!(read("productos.csv").starts_with('\u{feff}'));
        assert!(read("productos.csv").contains(";\"'+Anima; \"\"uno\"\"\";"));
        assert!(read("productos.csv").trim_end().ends_with(";0,05;2"));
        assert!(read("stock.csv").trim_end().ends_with(";-1;Pérdida;;rota;"));
        assert!(read("precios.csv").contains(";9090,50;0,05;;"));
        for (file, header, sql) in SHEETS {
            let columns = conn.prepare(sql).unwrap().column_count();
            assert_eq!(header.split(';').count(), columns, "{file}");
        }
        fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn a_preorder_picked_up_is_exported_as_web_not_other() {
        use crate::db::returns::{self, NewReturn, NewReturnItem};
        use crate::db::sales::{self, NewSale, NewSaleItem, Payment};

        let parent = std::env::temp_dir().join(format!("libsys-export-web-{}", std::process::id()));
        fs::create_dir_all(&parent).unwrap();
        let conn = open_in_memory().unwrap();
        let p = create(&conn, &comic("Saga", "1", 1000, 3)).unwrap();
        let s = sales::create(
            &conn,
            NewSale {
                items: vec![NewSaleItem {
                    product_id: p.id,
                    qty: 2,
                    discount_cents: 0,
                }],
                payment_method: Payment::Web,
                second_payment: None,
                discount_cents: 0,
                note: None,
                request_id: None,
                paid_day_start: Some("2026-12-10 03:00:00".into()),
            },
        )
        .unwrap();
        returns::create(
            &conn,
            &NewReturn {
                sale_id: s.id,
                items: vec![NewReturnItem {
                    item_id: s.items[0].id,
                    qty: 1,
                    damaged: false,
                }],
                payment_method: Payment::Web,
            },
        )
        .unwrap();

        let dir = write_all(&conn, &parent).unwrap();
        let read = |f: &str| fs::read_to_string(dir.join(f)).unwrap();
        assert!(read("ventas.csv").contains(";Completada;Web (ya pagado);"));
        assert!(read("devoluciones.csv").contains(";Web (ya pagado);"));
        fs::remove_dir_all(parent).unwrap();
    }
}
