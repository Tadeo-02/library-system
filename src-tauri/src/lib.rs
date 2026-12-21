mod backup;
mod commands;
// The shop's data and its rules live in the `library-db` crate (`db/`), shared with the server.
pub use library_db as db;
use library_db::error;
mod export;
mod lock;
mod online;
mod price_list;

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
            let backups = commands::BackupState::new(dir.clone());
            backups.run_before_upgrade();
            let conn = db::open(&file)?;
            app.manage(commands::Db(Mutex::new(conn)));
            app.manage(backups);
            app.manage(lock::Lock::new(dir.clone()));
            app.manage(online::Online::new(dir));
            // Online mode: send the queue and download changes. Does nothing in Local mode.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                handle
                    .state::<online::Online>()
                    .run(&handle.state::<commands::Db>());
            });
            // In the background, so a slow disk or USB drive doesn't delay the window.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                handle.state::<commands::BackupState>().run_automatic(&file);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::call,
            commands::connection_status,
            commands::pair_with_server,
            commands::go_online,
            commands::go_local,
            commands::problem_sales,
            commands::retry_problem_sale,
            commands::backup_status,
            commands::create_backup,
            commands::restore_backup,
            commands::set_backup_keep,
            commands::pick_backup_folder,
            commands::clear_backup_folder,
            commands::export_sheets,
            commands::open_price_list,
            commands::lock_status,
            commands::create_password,
            commands::unlock,
            commands::close_session,
            commands::change_password,
            commands::recover_password,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Library System");
}
