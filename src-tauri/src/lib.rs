mod commands;
pub mod db;
mod error;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            // Data lives in the OS app-data folder, e.g.
            // ~/.local/share/<identifier>/ on Linux, %APPDATA%\<identifier>\ on Windows.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("library.db"))?;
            app.manage(commands::Db(Mutex::new(conn)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::search_products,
            commands::matching_product_ids,
            commands::find_products_by_code,
            commands::product_detail,
            commands::product_options,
            commands::create_tag,
            commands::create_product,
            commands::update_product,
            commands::adjust_stock,
            commands::stock_movements,
            commands::preview_price_change,
            commands::apply_price_change,
            commands::create_sale,
            commands::void_sale,
            commands::sales_for_day,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Library System");
}
