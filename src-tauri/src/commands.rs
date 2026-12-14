//! Tauri commands: the only way the UI reaches the database.

use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

use crate::db::{self, prices, products, sales, stock, tags};
use crate::error::Result;

pub struct Db(pub Mutex<Connection>);

impl Db {
    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock can't leave SQLite half-written
        // (transactions roll back), so a poisoned lock is safe to reuse.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    schema_version: i64,
    product_count: i64,
}

#[tauri::command]
pub fn app_info(db: State<Db>) -> Result<AppInfo> {
    let conn = db.conn();
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        schema_version: db::schema_version(&conn)?,
        product_count: conn.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))?,
    })
}

/// Rows a list shows at most. More would be slow to draw on low-end PCs.
const LIST_LIMIT: u32 = 200;

#[tauri::command]
pub fn search_products(
    db: State<Db>,
    query: String,
    filter: Option<products::Filter>,
) -> Result<products::Page> {
    products::search(&db.conn(), &query, &filter.unwrap_or_default(), LIST_LIMIT)
}

#[tauri::command]
pub fn matching_product_ids(
    db: State<Db>,
    query: String,
    filter: Option<products::Filter>,
) -> Result<Vec<i64>> {
    products::matching_ids(&db.conn(), &query, &filter.unwrap_or_default())
}

#[tauri::command]
pub fn find_products_by_code(db: State<Db>, code: String) -> Result<Vec<products::Product>> {
    products::find_by_code(&db.conn(), &code)
}

#[tauri::command]
pub fn product_detail(db: State<Db>, id: i64) -> Result<products::Detail> {
    products::detail(&db.conn(), id)
}

#[tauri::command]
pub fn product_options(db: State<Db>) -> Result<products::Options> {
    products::options(&db.conn())
}

#[tauri::command]
pub fn create_tag(db: State<Db>, group: String, name: String) -> Result<i64> {
    tags::ensure(&db.conn(), &group, &name)
}

#[tauri::command]
pub fn create_product(db: State<Db>, product: products::NewProduct) -> Result<products::Product> {
    products::create(&db.conn(), &product)
}

#[tauri::command]
pub fn update_product(
    db: State<Db>,
    id: i64,
    product: products::Fields,
) -> Result<products::Product> {
    products::update(&db.conn(), id, &product)
}

#[tauri::command]
pub fn adjust_stock(
    db: State<Db>,
    product_id: i64,
    delta: i64,
    reason: stock::Reason,
    note: Option<String>,
) -> Result<products::Product> {
    stock::adjust(&db.conn(), product_id, delta, reason, note)
}

#[tauri::command]
pub fn stock_movements(db: State<Db>, product_id: i64) -> Result<Vec<stock::Movement>> {
    stock::movements(&db.conn(), product_id, 100)
}

#[tauri::command]
pub fn preview_price_change(
    db: State<Db>,
    change: prices::BulkChange,
) -> Result<Vec<prices::PreviewLine>> {
    prices::preview(&db.conn(), &change)
}

#[tauri::command]
pub fn apply_price_change(db: State<Db>, change: prices::BulkChange) -> Result<prices::Applied> {
    prices::apply(&db.conn(), &change)
}

#[tauri::command]
pub fn create_sale(db: State<Db>, sale: sales::NewSale) -> Result<sales::Sale> {
    sales::create(&db.conn(), sale)
}

#[tauri::command]
pub fn void_sale(db: State<Db>, id: i64) -> Result<sales::Sale> {
    sales::void(&db.conn(), id)
}

#[tauri::command]
pub fn sales_for_day(db: State<Db>, day: String) -> Result<Vec<sales::Sale>> {
    sales::list_for_day(&db.conn(), &day)
}
