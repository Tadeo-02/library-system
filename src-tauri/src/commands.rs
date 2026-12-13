//! Tauri commands: the only way the UI reaches the database.

use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

use crate::db::{self, products};
use crate::error::Result;

pub struct Db(pub Mutex<Connection>);

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    schema_version: i64,
    product_count: i64,
}

#[tauri::command]
pub fn app_info(db: State<Db>) -> Result<AppInfo> {
    let conn = db.0.lock().expect("db lock");
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        schema_version: db::schema_version(&conn)?,
        product_count: conn.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))?,
    })
}

#[tauri::command]
pub fn search_products(db: State<Db>, query: String) -> Result<Vec<products::Product>> {
    products::search(&db.0.lock().expect("db lock"), &query, 200)
}

#[tauri::command]
pub fn create_product(db: State<Db>, product: products::NewProduct) -> Result<products::Product> {
    products::create(&db.0.lock().expect("db lock"), product)
}
