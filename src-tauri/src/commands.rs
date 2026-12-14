//! Tauri commands: the only way the UI reaches the database.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::backup::{Backups, Item, Made, Settings};
use crate::db::{self, prices, products, sales, stock, tags};
use crate::error::Result;
use crate::export;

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

/// Rows each section of the history shows.
const HISTORY_LIMIT: u32 = 50;

#[tauri::command]
pub fn recent_sales(db: State<Db>) -> Result<Vec<sales::Sale>> {
    sales::recent(&db.conn(), HISTORY_LIMIT)
}

#[tauri::command]
pub fn price_history(db: State<Db>) -> Result<Vec<prices::Batch>> {
    prices::history(&db.conn(), HISTORY_LIMIT)
}

#[tauri::command]
pub fn preview_price_undo(db: State<Db>, id: i64) -> Result<Vec<prices::UndoLine>> {
    prices::preview_undo(&db.conn(), id)
}

#[tauri::command]
pub fn undo_price_change(db: State<Db>, id: i64, overwrite: bool) -> Result<prices::Applied> {
    prices::undo(&db.conn(), id, overwrite)
}

#[tauri::command]
pub fn stock_history(db: State<Db>) -> Result<Vec<stock::Manual>> {
    stock::history(&db.conn(), HISTORY_LIMIT)
}

#[tauri::command]
pub fn undo_stock_movement(db: State<Db>, id: i64) -> Result<products::Product> {
    stock::undo(&db.conn(), id)
}

/// Backups, one at a time.
pub struct BackupState(Mutex<BackupInner>);

struct BackupInner {
    backups: Backups,
    /// What went wrong with the last automatic backup, for the Backups screen.
    auto_error: Option<String>,
}

impl BackupState {
    pub fn new(data_dir: PathBuf) -> Self {
        Self(Mutex::new(BackupInner {
            backups: Backups::new(data_dir),
            auto_error: None,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, BackupInner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Call it before opening the database, which brings its schema up to date. If it fails the
    /// app goes on: a shop that can't open the app is worse off, and the screen shows the error.
    pub fn run_before_upgrade(&self) {
        let mut inner = self.lock();
        if let Err(e) = inner.backups.create_before_upgrade() {
            inner.set_auto_error(Some(e.to_string()));
        }
    }

    /// Back up when the app starts and, while it is open, every two hours if something changed.
    /// Never returns. Uses its own connection, so selling doesn't wait for it.
    pub fn run_automatic(&self, database: &Path) {
        let conn = match Connection::open(database) {
            Ok(conn) => conn,
            Err(e) => return self.lock().set_auto_error(Some(e.to_string())),
        };
        // SQLite changes this number when another connection saves something.
        let version = || conn.pragma_query_value(None, "data_version", |r| r.get::<_, i64>(0));
        let mut saved = None;
        loop {
            let now = version().ok();
            if now.is_none() || now != saved {
                let mut inner = self.lock();
                match inner.backups.create_if_due(&conn) {
                    Ok(Some(made)) => {
                        saved = now;
                        inner.set_auto_error(made.extra_error);
                    }
                    Ok(None) => {}
                    Err(e) => inner.set_auto_error(Some(e.to_string())),
                }
            }
            std::thread::sleep(AUTO_CHECK);
        }
    }
}

/// How often to look whether an automatic backup is due.
const AUTO_CHECK: Duration = Duration::from_secs(10 * 60);

impl BackupInner {
    fn set_auto_error(&mut self, error: Option<String>) {
        if let Some(e) = &error {
            log::error!("automatic backup: {e}");
        }
        self.auto_error = error;
    }
}

#[derive(Serialize)]
pub struct BackupStatus {
    dir: PathBuf,
    settings: Settings,
    items: Vec<Item>,
    auto_error: Option<String>,
}

// `(async)` runs these off the main thread: a slow drive must not freeze the window.

#[tauri::command(async)]
pub fn backup_status(state: State<BackupState>) -> Result<BackupStatus> {
    let inner = state.lock();
    Ok(BackupStatus {
        dir: inner.backups.dir(),
        settings: inner.backups.settings(),
        items: inner.backups.list()?,
        auto_error: inner.auto_error.clone(),
    })
}

#[tauri::command(async)]
pub fn create_backup(state: State<BackupState>, db: State<Db>) -> Result<Made> {
    let mut inner = state.lock();
    let made = inner.backups.create(&db.conn())?;
    inner.auto_error = None;
    Ok(made)
}

#[tauri::command(async)]
pub fn restore_backup(
    state: State<BackupState>,
    db: State<Db>,
    name: String,
    in_extra: bool,
) -> Result<Made> {
    state
        .lock()
        .backups
        .restore(&mut db.conn(), &name, in_extra)
}

#[tauri::command(async)]
pub fn set_backup_keep(state: State<BackupState>, keep: usize) -> Result<()> {
    state.lock().backups.set_keep(keep)
}

/// Ask for the second folder. `false` when the person closes the dialog.
#[tauri::command(async)]
pub fn pick_backup_folder(app: AppHandle, state: State<BackupState>) -> Result<bool> {
    let Some(picked) = app.dialog().file().blocking_pick_folder() else {
        return Ok(false);
    };
    let dir = picked
        .into_path()
        .map_err(|e| crate::error::Error::Invalid(e.to_string()))?;
    state.lock().backups.set_extra_dir(Some(dir))?;
    Ok(true)
}

#[tauri::command(async)]
pub fn clear_backup_folder(state: State<BackupState>) -> Result<()> {
    state.lock().backups.set_extra_dir(None)
}

/// Write the data as spreadsheets to the second folder, or to one picked now when there is
/// none connected. Returns where they are, or `None` when the person closes the dialog.
#[tauri::command(async)]
pub fn export_sheets(app: AppHandle, state: State<BackupState>) -> Result<Option<PathBuf>> {
    let (database, extra) = {
        let backups = &state.lock().backups;
        (backups.database(), backups.settings().extra_dir)
    };
    let dir = match extra.filter(|d| d.is_dir()) {
        Some(dir) => dir,
        None => match app.dialog().file().blocking_pick_folder() {
            Some(picked) => picked
                .into_path()
                .map_err(|e| crate::error::Error::Invalid(e.to_string()))?,
            None => return Ok(None),
        },
    };
    // Its own connection, so selling doesn't wait for a slow drive.
    export::write_all(&Connection::open(database)?, &dir).map(Some)
}
