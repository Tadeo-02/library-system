//! One entry point for every command that reads or writes the shop's data: `handle(name, args)`.
//!
//! The UI calls it through the `call` Tauri command. The server planned in
//! `docs/arquitectura-2-pcs.md` will call this same function, so the rules live in one place.
//! Backups, folder dialogs and spreadsheet exports are not here: they belong to each PC.

use rusqlite::Connection;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate as db;
use crate::error::{Error, Result};
use crate::{exchanges, prices, products, reports, returns, sales, stock, tags};

/// Rows a list shows at most. More would be slow to draw on low-end PCs.
const LIST_LIMIT: u32 = 200;
/// Rows each section of the history shows.
const HISTORY_LIMIT: u32 = 50;

/// Commands that only read. In online mode they run on the PC's copy; every other command changes data and
/// goes to the server (plan in `docs/arquitectura-2-pcs.md`).
pub const READS: &[&str] = &[
    "app_info",
    "search_products",
    "matching_product_ids",
    "find_products_by_code",
    "product_detail",
    "product_options",
    "stock_movements",
    "preview_price_change",
    "preview_price_import",
    "sales_for_day",
    "prices_on_day",
    "recent_sales",
    "preview_return",
    "returns_for_day",
    "sales_by_month",
    "best_sellers",
    "price_history",
    "preview_price_undo",
    "stock_history",
];

pub fn is_read(name: &str) -> bool {
    READS.contains(&name)
}

/// Run the command `name` with its arguments, a JSON object, and return its result as JSON.
pub fn handle(conn: &Connection, name: &str, args: Value) -> Result<Value> {
    let args = if args.is_null() {
        Value::Object(Default::default())
    } else {
        args
    };
    match name {
        "app_info" => to_json(app_info(conn)?),
        "search_products" => {
            let a: Search = parse(name, args)?;
            to_json(products::search(
                conn,
                &a.query,
                &a.filter.unwrap_or_default(),
                LIST_LIMIT,
            )?)
        }
        "matching_product_ids" => {
            let a: Search = parse(name, args)?;
            to_json(products::matching_ids(
                conn,
                &a.query,
                &a.filter.unwrap_or_default(),
            )?)
        }
        "find_products_by_code" => {
            let a: Code = parse(name, args)?;
            to_json(products::find_by_code(conn, &a.code)?)
        }
        "product_detail" => {
            let a: Id = parse(name, args)?;
            to_json(products::detail(conn, a.id)?)
        }
        "product_options" => to_json(products::options(conn)?),
        "create_tag" => {
            let a: NewTag = parse(name, args)?;
            to_json(tags::ensure(conn, &a.group, &a.name)?)
        }
        "rename_category" => {
            let a: RenameCategory = parse(name, args)?;
            to_json(tags::rename_category(conn, a.id, &a.name)?)
        }
        "set_category_active" => {
            let a: SetActive = parse(name, args)?;
            to_json(tags::set_category_active(conn, a.id, a.active)?)
        }
        "create_product" => {
            let a: CreateProduct = parse(name, args)?;
            to_json(products::load(conn, &a.product)?)
        }
        "update_product" => {
            let a: UpdateProduct = parse(name, args)?;
            to_json(products::update(conn, a.id, &a.product)?)
        }
        "set_product_active" => {
            let a: SetActive = parse(name, args)?;
            to_json(products::set_active(conn, a.id, a.active)?)
        }
        "add_sizes" => {
            let a: AddSizes = parse(name, args)?;
            to_json(products::add_sizes(conn, a.id, &a.sizes)?)
        }
        "adjust_stock" => {
            let a: AdjustStock = parse(name, args)?;
            to_json(stock::adjust(
                conn,
                a.product_id,
                a.delta,
                a.reason,
                a.note,
                a.cost_cents,
                a.day_start.as_deref(),
            )?)
        }
        "stock_movements" => {
            let a: ProductId = parse(name, args)?;
            to_json(stock::movements(conn, a.product_id, 100)?)
        }
        "preview_price_change" => {
            let a: PriceChange = parse(name, args)?;
            to_json(prices::preview(conn, &a.change)?)
        }
        "preview_price_import" => {
            let a: PriceImport = parse(name, args)?;
            to_json(prices::preview_import(conn, &a.rows)?)
        }
        "apply_price_import" => {
            let a: ApplyPriceImport = parse(name, args)?;
            to_json(prices::apply_import(conn, &a.prices, a.note.as_deref())?)
        }
        "apply_price_change" => {
            let a: PriceChange = parse(name, args)?;
            to_json(prices::apply(conn, &a.change)?)
        }
        "create_sale" => {
            let a: CreateSale = parse(name, args)?;
            to_json(sales::create(conn, a.sale)?)
        }
        "create_late_sale" => {
            let a: CreateLateSale = parse(name, args)?;
            to_json(sales::create_late(conn, a.sale)?)
        }
        "prices_on_day" => {
            let a: PricesOnDay = parse(name, args)?;
            to_json(sales::prices_on_day(conn, &a.day_start, &a.product_ids)?)
        }
        "void_sale" => {
            let a: Id = parse(name, args)?;
            to_json(sales::void(conn, a.id)?)
        }
        "sales_for_day" => {
            let a: Day = parse(name, args)?;
            to_json(sales::list_for_day(conn, &a.day)?)
        }
        "preview_return" => {
            let a: Return = parse(name, args)?;
            to_json(returns::preview(conn, &a.new_return)?)
        }
        "create_return" => {
            let a: Return = parse(name, args)?;
            to_json(returns::create(conn, &a.new_return)?)
        }
        "create_exchange" => {
            let a: Exchange = parse(name, args)?;
            to_json(exchanges::create(conn, &a.exchange)?)
        }
        "returns_for_day" => {
            let a: Day = parse(name, args)?;
            to_json(returns::list_for_day(conn, &a.day)?)
        }
        "sales_by_month" => {
            let a: Year = parse(name, args)?;
            to_json(reports::sales_by_month(conn, a.year)?)
        }
        "best_sellers" => to_json(reports::best_sellers(conn, parse(name, args)?)?),
        "recent_sales" => to_json(sales::recent(conn, HISTORY_LIMIT)?),
        "price_history" => to_json(prices::history(conn, HISTORY_LIMIT)?),
        "preview_price_undo" => {
            let a: Id = parse(name, args)?;
            to_json(prices::preview_undo(conn, a.id)?)
        }
        "undo_price_change" => {
            let a: UndoPrice = parse(name, args)?;
            to_json(prices::undo(conn, a.id, a.overwrite)?)
        }
        "stock_history" => to_json(stock::history(conn, HISTORY_LIMIT)?),
        "undo_stock_movement" => {
            let a: Id = parse(name, args)?;
            to_json(stock::undo(conn, a.id)?)
        }
        _ => Err(Error::Invalid(format!("Comando desconocido: {name}"))),
    }
}

#[derive(serde::Serialize)]
struct AppInfo {
    version: &'static str,
    schema_version: i64,
    product_count: i64,
}

fn app_info(conn: &Connection) -> Result<AppInfo> {
    Ok(AppInfo {
        // The app's version: this crate and the app share `workspace.package.version`.
        version: env!("CARGO_PKG_VERSION"),
        schema_version: db::schema_version(conn)?,
        product_count: conn.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))?,
    })
}

/// The arguments of the command `name`.
pub fn parse<T: DeserializeOwned>(name: &str, args: Value) -> Result<T> {
    serde_json::from_value(args)
        .map_err(|e| Error::Invalid(format!("Datos inválidos para {name}: {e}")))
}

pub fn to_json<T: serde::Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| Error::Invalid(e.to_string()))
}

#[derive(Deserialize)]
struct Search {
    query: String,
    filter: Option<products::Filter>,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Id {
    id: i64,
}

#[derive(Deserialize)]
struct ProductId {
    product_id: i64,
}

#[derive(Deserialize)]
struct NewTag {
    group: String,
    name: String,
}

#[derive(Deserialize)]
struct RenameCategory {
    id: i64,
    name: String,
}

#[derive(Deserialize)]
struct SetActive {
    id: i64,
    active: bool,
}

#[derive(Deserialize)]
struct CreateProduct {
    product: products::NewProduct,
}

#[derive(Deserialize)]
struct UpdateProduct {
    id: i64,
    product: products::Fields,
}

#[derive(Deserialize)]
struct PriceImport {
    rows: Vec<prices::ListRow>,
}

#[derive(Deserialize)]
struct ApplyPriceImport {
    prices: Vec<prices::ImportPrice>,
    note: Option<String>,
}

#[derive(Deserialize)]
struct AddSizes {
    id: i64,
    sizes: Vec<products::NewSize>,
}

#[derive(Deserialize)]
struct AdjustStock {
    product_id: i64,
    delta: i64,
    reason: stock::Reason,
    note: Option<String>,
    /// A purchase's total cost (stock rule 13).
    #[serde(default)]
    cost_cents: Option<i64>,
    /// A purchase of something sold at a fair: when its day started here, in UTC (sales rule 18).
    #[serde(default)]
    day_start: Option<String>,
}

#[derive(Deserialize)]
struct PriceChange {
    change: prices::BulkChange,
}

#[derive(Deserialize)]
struct CreateSale {
    sale: sales::NewSale,
}

#[derive(Deserialize)]
struct CreateLateSale {
    sale: sales::LateSale,
}

#[derive(Deserialize)]
struct Return {
    new_return: returns::NewReturn,
}

#[derive(Deserialize)]
struct Exchange {
    exchange: exchanges::NewExchange,
}

#[derive(Deserialize)]
struct PricesOnDay {
    day_start: String,
    product_ids: Vec<i64>,
}

#[derive(Deserialize)]
struct Day {
    day: String,
}

#[derive(Deserialize)]
pub struct Year {
    pub year: i32,
}

#[derive(Deserialize)]
struct UndoPrice {
    id: i64,
    overwrite: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn new_product(conn: &Connection, title: &str, price: i64, stock: i64) -> i64 {
        let p = handle(
            conn,
            "create_product",
            json!({ "product": {
                "kind": "comic", "isbn": null, "barcode": null, "title": title,
                "contributors": [], "publisher": null, "series": null, "issue_number": null,
                "volume": null, "series_total": null, "edition": null, "variant": null,
                "format": null, "pages": null, "release_date": null, "is_preorder": false,
                "price_cents": price, "tag_ids": [], "initial_stock": stock
            }}),
        )
        .unwrap();
        p["id"].as_i64().unwrap()
    }

    #[test]
    fn runs_commands_by_name() {
        let conn = db::open_in_memory().unwrap();
        let id = new_product(&conn, "Saga 1", 1500, 3);
        let page = handle(&conn, "search_products", json!({ "query": "saga" })).unwrap();
        assert_eq!(page["total"], 1);
        let p = handle(
            &conn,
            "adjust_stock",
            json!({ "product_id": id, "delta": 2, "reason": "purchase", "note": null, "cost_cents": 1000 }),
        )
        .unwrap();
        assert_eq!(p["stock_qty"], 5);
        let info = handle(&conn, "app_info", Value::Null).unwrap();
        assert_eq!(info["product_count"], 1);
    }

    #[test]
    fn returns_the_rules_errors_as_they_are() {
        let conn = db::open_in_memory().unwrap();
        let id = new_product(&conn, "Saga 1", 1500, 1);
        let err = handle(
            &conn,
            "create_sale",
            json!({ "sale": { "items": [{ "product_id": id, "qty": 2 }], "payment_method": "cash" } }),
        )
        .unwrap_err();
        assert_eq!(err.to_string(), "\"Saga 1\": solo hay 1 en stock");
    }

    #[test]
    fn refuses_unknown_commands_and_bad_arguments() {
        let conn = db::open_in_memory().unwrap();
        let err = handle(&conn, "drop_everything", json!({})).unwrap_err();
        assert_eq!(err.to_string(), "Comando desconocido: drop_everything");
        let err = handle(&conn, "product_detail", json!({ "id": "x" })).unwrap_err();
        assert!(
            err.to_string()
                .starts_with("Datos inválidos para product_detail")
        );
    }

    /// A read never writes: it runs on the PC's copy in online mode.
    #[test]
    fn reads_change_nothing() {
        let conn = db::open_in_memory().unwrap();
        let id = new_product(&conn, "Saga 1", 1500, 3);
        let sale = handle(
            &conn,
            "create_sale",
            json!({ "sale": { "items": [{ "product_id": id, "qty": 1 }], "payment_method": "cash" } }),
        )
        .unwrap();
        let version = || -> i64 {
            conn.query_row("SELECT total_changes()", [], |r| r.get(0))
                .unwrap()
        };
        let before = version();
        let args = json!({
            "query": "saga", "code": "1", "id": id, "product_id": id, "day": "2026-12-16", "year": 2026, "month": 12, "kind": null,
            "change": { "mode": "percent", "value": 1000, "product_ids": [id], "note": null },
            "new_return": {
                "sale_id": sale["id"], "payment_method": "cash",
                "items": [{ "item_id": sale["items"][0]["id"], "qty": 1 }]
            }
        });
        // The return is a good one, so its preview gets all the way.
        assert!(handle(&conn, "preview_return", args.clone()).is_ok());
        for name in READS {
            let _ = handle(&conn, name, args.clone());
        }
        assert_eq!(version(), before);
    }

    /// Every command `src/lib/api.ts` calls has a handler here.
    #[test]
    fn handles_every_command_the_ui_calls() {
        let api = include_str!("../../../src/lib/api.ts");
        // `call<Type>('name'`: the type never has a parenthesis, the function's own signature does.
        let names: Vec<&str> = api
            .split("call<")
            .skip(1)
            .filter_map(|rest| rest.split_once(">('"))
            .filter(|(ty, _)| !ty.contains('('))
            .filter_map(|(_, after)| after.split('\'').next())
            .collect();
        assert!(names.len() >= 20, "found only {names:?}");
        let conn = db::open_in_memory().unwrap();
        for name in names {
            if let Err(e) = handle(&conn, name, json!({})) {
                assert!(!e.to_string().starts_with("Comando desconocido"), "{name}");
            }
        }
    }
}
