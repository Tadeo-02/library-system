mod backup;
mod commands;
pub mod db;
mod error;
mod export;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            let file = dir.join("library.db");
            let backups = commands::BackupState::new(dir);
            backups.run_before_upgrade();
            let conn = db::open(&file)?;
            app.manage(commands::Db(Mutex::new(conn)));
            app.manage(backups);
            // In the background, so a slow disk or USB drive doesn't delay the window.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                handle.state::<commands::BackupState>().run_automatic(&file);
            });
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
            commands::recent_sales,
            commands::price_history,
            commands::preview_price_undo,
            commands::undo_price_change,
            commands::stock_history,
            commands::undo_stock_movement,
            commands::backup_status,
            commands::create_backup,
            commands::restore_backup,
            commands::set_backup_keep,
            commands::pick_backup_folder,
            commands::clear_backup_folder,
            commands::export_sheets,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Library System");
}
