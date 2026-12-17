//! Tauri commands: the only way the UI reaches the database. Data goes through `call`; backups,
//! folder dialogs and exports have their own commands, because they belong to each PC.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::backup::{Backups, Item, Made, Settings};
use crate::db::outbox;
use crate::error::{Error, Result};
use crate::export;
use crate::online::{self, Online};

pub struct Db(pub Mutex<Connection>);

impl Db {
    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock can't leave SQLite half-written
        // (transactions roll back), so a poisoned lock is safe to reuse.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Every command that reads or writes the shop's data goes through `db::handle`: see
/// `src-tauri/db/src/handle.rs`. `args` is a JSON object with the command's arguments. In online mode,
/// `online.rs` decides where each one runs. Off the main thread: a change may wait for the server.
#[tauri::command(async)]
pub fn call(
    db: State<Db>,
    online: State<Online>,
    name: String,
    args: Option<Value>,
) -> Result<Value> {
    online.call(&db, &name, args.unwrap_or(Value::Null))
}

// Online mode belongs to each PC: its own commands, not `call`.

#[tauri::command(async)]
pub fn connection_status(db: State<Db>, online: State<Online>) -> Result<online::Status> {
    online.status(&db)
}

#[tauri::command(async)]
pub fn pair_with_server(
    online: State<Online>,
    server_url: String,
    device_name: String,
    code: String,
) -> Result<()> {
    online.pair(&server_url, &device_name, &code)
}

/// Back up this PC's data, then replace it with the server's.
#[tauri::command(async)]
pub fn go_online(db: State<Db>, online: State<Online>, backups: State<BackupState>) -> Result<()> {
    online.go_online(&db, || {
        let mut inner = backups.lock();
        let made = inner.backups.create(&db.conn())?;
        inner.auto_error = made.extra_error;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn go_local(db: State<Db>, online: State<Online>) -> Result<()> {
    online.go_local(&db)
}

#[tauri::command(async)]
pub fn problem_sales(db: State<Db>) -> Result<Vec<outbox::Problem>> {
    outbox::problems(&db.conn())
}

#[tauri::command(async)]
pub fn retry_problem_sale(db: State<Db>, online: State<Online>, id: i64) -> Result<()> {
    online.retry(&db, id)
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
    online: State<Online>,
    name: String,
    in_extra: bool,
) -> Result<Made> {
    // The PC's copy comes from the server: restoring is done there (plan, "Copias de seguridad").
    if online.is_online() {
        return Err(Error::Invalid(
            "En modo En línea, las copias se restauran en el servidor, no en esta PC.".into(),
        ));
    }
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
        .map_err(|e| Error::Invalid(e.to_string()))?;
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
                .map_err(|e| Error::Invalid(e.to_string()))?,
            None => return Ok(None),
        },
    };
    // Its own connection, so selling doesn't wait for a slow drive.
    export::write_all(&Connection::open(database)?, &dir).map(Some)
}
