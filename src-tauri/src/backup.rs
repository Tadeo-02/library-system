//! Database backups: plain copies of the database file, made with SQLite's online backup so
//! they are safe while the app is in use.
//!
//! They live in `<app data>/backups`, next to the copies `npm run update` makes
//! (`desktop/backup.js`), so both use the same file names and the same limit. A second folder,
//! such as a USB drive, can get a copy of each one.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, backup};
use serde::{Deserialize, Serialize};

use crate::db;
use crate::error::{Error, Result};

const KEEP_DEFAULT: usize = 14;
const KEEP_MAX: usize = 365;
/// SQLite can keep recent changes in files next to the database.
const PARTS: [&str; 3] = ["", "-wal", "-shm"];

/// Kept in a file and not in the database, so restoring a backup doesn't change it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Second folder that gets a copy of every backup.
    pub extra_dir: Option<PathBuf>,
    /// When the second folder got its newest backup (UTC). Kept here to know it while the
    /// drive is unplugged.
    pub extra_at: Option<String>,
    /// How many backups, and how many days, each folder keeps. See `rotate`.
    pub keep: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            extra_dir: None,
            extra_at: None,
            keep: KEEP_DEFAULT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub name: String,
    /// UTC, "YYYY-MM-DD HH:MM:SS".
    pub created_at: String,
    pub size: u64,
    /// Only in the second folder, e.g. made on another computer.
    pub in_extra: bool,
}

#[derive(Debug, Serialize)]
pub struct Made {
    pub name: String,
    /// The backup was made, but the copy to the second folder failed.
    pub extra_error: Option<String>,
}

/// The app's data folder, as backups see it.
pub struct Backups {
    data_dir: PathBuf,
}

impl Backups {
    pub fn new(data_dir: PathBuf) -> Self {
        Self { data_dir }
    }

    pub fn database(&self) -> PathBuf {
        self.data_dir.join("library.db")
    }

    pub fn dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    fn settings_file(&self) -> PathBuf {
        self.data_dir.join("backup-settings.json")
    }

    /// A missing or damaged file means the defaults: backups must go on either way.
    pub fn settings(&self) -> Settings {
        let mut s: Settings = fs::read(self.settings_file())
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        s.keep = s.keep.clamp(1, KEEP_MAX);
        s
    }

    fn save_settings(&self, s: &Settings) -> Result<()> {
        let text = serde_json::to_vec_pretty(s).map_err(std::io::Error::from)?;
        Ok(fs::write(self.settings_file(), text)?)
    }

    pub fn set_keep(&self, keep: usize) -> Result<()> {
        if !(1..=KEEP_MAX).contains(&keep) {
            return Err(Error::Invalid(format!(
                "Se pueden guardar entre 1 y {KEEP_MAX} copias"
            )));
        }
        self.save_settings(&Settings {
            keep,
            ..self.settings()
        })
    }

    pub fn set_extra_dir(&self, dir: Option<PathBuf>) -> Result<()> {
        if let Some(dir) = &dir {
            fs::create_dir_all(self.dir())?;
            if dir.canonicalize()? == self.dir().canonicalize()? {
                return Err(Error::Invalid(
                    "Las copias ya se guardan en esa carpeta. Elegir otra".into(),
                ));
            }
        }
        let newest = dir.as_deref().map(|d| list_dir(d, true)).transpose()?;
        self.save_settings(&Settings {
            extra_dir: dir,
            extra_at: newest.and_then(|items| Some(items.first()?.created_at.clone())),
            ..self.settings()
        })
    }

    /// Newest first. Includes the second folder's backups when it is connected.
    pub fn list(&self) -> Result<Vec<Item>> {
        let mut items = list_dir(&self.dir(), false)?;
        if let Some(extra) = self.settings().extra_dir {
            for item in list_dir(&extra, true).unwrap_or_default() {
                if !items.iter().any(|i| i.name == item.name) {
                    items.push(item);
                }
            }
        }
        sort_newest_first(&mut items);
        Ok(items)
    }

    /// Make a backup, copy it to the second folder and drop the oldest ones.
    pub fn create(&self, conn: &Connection) -> Result<Made> {
        let made = self.create_only(conn)?;
        rotate(&self.dir(), self.settings().keep)?;
        Ok(made)
    }

    fn create_only(&self, conn: &Connection) -> Result<Made> {
        let dir = self.dir();
        fs::create_dir_all(&dir)?;
        let stamp: String =
            conn.query_row("SELECT strftime('%Y-%m-%dT%H-%M-%S', 'now')", [], |r| {
                r.get(0)
            })?;
        // Backups made in the same second are numbered after the newest one, never reusing a
        // name that was just dropped, or one that only the second folder has.
        let last = self
            .list()?
            .iter()
            .filter(|i| i.name.starts_with(&format!("library-{stamp}")))
            .map(number)
            .max();
        let name = match last {
            None => format!("library-{stamp}.db"),
            Some(n) => format!("library-{stamp}-{}.db", n + 1),
        };
        // Finish under another name first: a half-made file never looks like a backup.
        let part = dir.join(format!("{name}.part"));
        let written =
            write_copy(conn, &part).and_then(|()| Ok(fs::rename(&part, dir.join(&name))?));
        if written.is_err() {
            remove_parts(&part);
        }
        written?;

        let extra_error = self
            .copy_to_extra(&name)
            .err()
            .map(|e| format!("La copia no llegó a la segunda carpeta: {e}"));
        Ok(Made { name, extra_error })
    }

    fn copy_to_extra(&self, name: &str) -> Result<()> {
        let settings = self.settings();
        let Some(extra) = settings.extra_dir.clone() else {
            return Ok(());
        };
        // Don't create it: an unplugged drive would leave the copy on this disk.
        if !extra.is_dir() {
            return Err(Error::Invalid(format!(
                "{} no está conectada",
                extra.display()
            )));
        }
        let part = extra.join(format!("{name}.part"));
        let copied = fs::copy(self.dir().join(name), &part)
            .and_then(|_| fs::File::options().write(true).open(&part)?.sync_all())
            .and_then(|()| fs::rename(&part, extra.join(name)));
        if copied.is_err() {
            remove_parts(&part);
        }
        copied?;
        let keep = settings.keep;
        self.save_settings(&Settings {
            extra_at: created_at(name),
            ..settings
        })?;
        rotate(&extra, keep)
    }

    /// The automatic backup. `None` when the newest one is less than two hours old.
    pub fn create_if_due(&self, conn: &Connection) -> Result<Option<Made>> {
        let newest = list_dir(&self.dir(), false)?
            .into_iter()
            .map(|i| i.created_at)
            .max();
        let done: bool = conn.query_row(
            "SELECT coalesce(abs(julianday('now') - julianday(?1)) * 24 < 1.99, 0)",
            [newest],
            |r| r.get(0),
        )?;
        if done {
            return Ok(None);
        }
        self.create(conn).map(Some)
    }

    /// A backup of the database as it was, before this version of the app changes its schema.
    /// `None` when there is nothing to change.
    pub fn create_before_upgrade(&self) -> Result<Option<Made>> {
        if !self.database().exists() {
            return Ok(None);
        }
        let conn = Connection::open(self.database())?;
        let version = db::schema_version(&conn)?;
        if version == 0 || version >= db::latest_schema_version() {
            return Ok(None);
        }
        self.create(&conn).map(Some)
    }

    /// Put a backup in place of the current data. The current data is backed up first.
    pub fn restore(&self, conn: &mut Connection, name: &str, in_extra: bool) -> Result<Made> {
        // Only names from the list, so a name can't point outside the folders.
        if !self
            .list()?
            .iter()
            .any(|i| i.name == name && i.in_extra == in_extra)
        {
            return Err(Error::Invalid("Esa copia ya no está".into()));
        }
        let dir = match self.settings().extra_dir {
            Some(extra) if in_extra => extra,
            _ => self.dir(),
        };
        let source = open_backup(&dir.join(name))?;
        // Not `create`: dropping old backups now could drop the one being restored.
        let safety = self.create_only(conn)?;
        if let Err(e) = replace(conn, &source) {
            replace(conn, &open_backup(&self.dir().join(&safety.name))?)?;
            return Err(e);
        }
        drop(source);
        rotate(&self.dir(), self.settings().keep)?;
        Ok(safety)
    }
}

/// "library-2026-12-14T03-11-55.db" -> "2026-12-14 03:11:55". `None` for any other file.
fn created_at(name: &str) -> Option<String> {
    let stamp = name.strip_prefix("library-")?.strip_suffix(".db")?;
    let shape = |(i, b): (usize, u8)| match i {
        4 | 7 | 13 | 16 | 19 => b == b'-',
        10 => b == b'T',
        _ => b.is_ascii_digit(),
    };
    if stamp.len() < 19 || stamp.len() == 20 || !stamp.bytes().enumerate().all(shape) {
        return None;
    }
    Some(format!(
        "{} {}",
        &stamp[..10],
        stamp[11..19].replace('-', ":")
    ))
}

/// Tells apart backups made in the same second: 3 for "library-2026-12-14T03-11-55-3.db".
fn number(item: &Item) -> u32 {
    item.name
        .trim_end_matches(".db")
        .get(28..)
        .and_then(|n| n.parse().ok())
        .unwrap_or(1)
}

fn sort_newest_first(items: &mut [Item]) {
    items.sort_by(|a, b| (&b.created_at, number(b)).cmp(&(&a.created_at, number(a))));
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

fn remove_parts(path: &Path) {
    for part in PARTS {
        let _ = fs::remove_file(with_suffix(path, part));
    }
}

/// Newest first. A folder that doesn't exist has no backups.
fn list_dir(dir: &Path, in_extra: bool) -> Result<Vec<Item>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if let Some(created_at) = created_at(&name) {
            items.push(Item {
                size: entry.metadata()?.len(),
                name,
                created_at,
                in_extra,
            });
        }
    }
    sort_newest_first(&mut items);
    Ok(items)
}

/// Drop old backups. Keeps the newest `keep`, plus the newest one of each of the last `keep`
/// days that have any: many backups in one day can't push out the earlier days.
/// `desktop/backup.js` follows the same rule.
fn rotate(dir: &Path, keep: usize) -> Result<()> {
    let clock = Connection::open_in_memory()?;
    let mut local_day = clock.prepare("SELECT date(?1, 'localtime')")?;
    let mut days: Vec<Option<String>> = Vec::new();
    for (i, item) in list_dir(dir, false)?.into_iter().enumerate() {
        let day = local_day.query_row([&item.created_at], |r| r.get(0))?;
        // Newest first, so the first one seen of a day is its newest.
        let first_of_day = !days.contains(&day);
        if first_of_day {
            days.push(day);
        }
        if i < keep || (first_of_day && days.len() <= keep) {
            continue;
        }
        fs::remove_file(dir.join(&item.name))?;
        remove_parts(&dir.join(&item.name));
    }
    Ok(())
}

fn copy_pages(from: &Connection, to: &mut Connection) -> Result<()> {
    Ok(backup::Backup::new(from, to)?.run_to_completion(1000, Duration::from_millis(5), None)?)
}

fn write_copy(conn: &Connection, path: &Path) -> Result<()> {
    remove_parts(path);
    let mut copy = Connection::open(path)?;
    copy_pages(conn, &mut copy)?;
    // One file with everything in it, easy to carry around.
    copy.pragma_update(None, "journal_mode", "DELETE")?;
    check(&copy)?;
    copy.close().map_err(|(_, e)| e)?;
    Ok(())
}

fn check(conn: &Connection) -> Result<()> {
    let result: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if result != "ok" {
        return Err(Error::Invalid("La copia está dañada".into()));
    }
    Ok(())
}

/// Open a backup to restore it, after checking that this app can use it.
fn open_backup(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let damaged = |_| Error::Invalid("La copia está dañada".into());
    let version = db::schema_version(&conn).map_err(|_| damaged(()))?;
    check(&conn).map_err(|_| damaged(()))?;
    if version > db::latest_schema_version() {
        return Err(Error::Invalid(
            "La copia es de una versión más nueva de la app. Actualizar la app primero".into(),
        ));
    }
    if !db::is_ours(&conn)? {
        return Err(Error::Invalid(
            "Ese archivo no es una copia de esta app. No se cambió nada".into(),
        ));
    }
    Ok(conn)
}

fn replace(conn: &mut Connection, source: &Connection) -> Result<()> {
    copy_pages(source, conn)?;
    // A backup from an older version needs the newer migrations.
    db::prepare(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A data folder with a real database file in it.
    fn setup() -> (Dir, Backups, Connection) {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "libsys-backup-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let conn = db::open(&dir.join("library.db")).unwrap();
        (Dir(dir.clone()), Backups::new(dir), conn)
    }

    fn add(conn: &Connection, title: &str) {
        conn.execute(
            "INSERT INTO products (kind, title) VALUES ('comic', ?1)",
            [title],
        )
        .unwrap();
    }

    fn titles(conn: &Connection) -> Vec<String> {
        conn.prepare("SELECT title FROM products ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn fake(dir: &Path, day: u32) -> String {
        let name = format!("library-2020-01-{day:02}T12-00-00.db");
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(&name), "x").unwrap();
        name
    }

    #[test]
    fn a_backup_is_one_complete_file() {
        let (_dir, b, conn) = setup();
        add(&conn, "Saga");
        let made = b.create(&conn).unwrap();
        assert_eq!(made.extra_error, None);
        // Everything is in the file, though the newest rows were still in the -wal file.
        assert_eq!(fs::read_dir(b.dir()).unwrap().count(), 1);
        let copy = Connection::open(b.dir().join(&made.name)).unwrap();
        assert_eq!(titles(&copy), ["Saga"]);
        assert_eq!(b.list().unwrap()[0].name, made.name);
    }

    #[test]
    fn two_backups_in_one_second_are_both_kept() {
        let (_dir, b, conn) = setup();
        let made: Vec<_> = (0..3).map(|_| b.create(&conn).unwrap().name).collect();
        let listed: Vec<_> = b
            .list()
            .unwrap()
            .into_iter()
            .rev()
            .map(|i| i.name)
            .collect();
        assert_eq!(listed, made);
    }

    #[test]
    fn keeps_the_newest_and_leaves_other_files_alone() {
        let (_dir, b, conn) = setup();
        for day in 1..=5 {
            fake(&b.dir(), day);
        }
        fs::write(b.dir().join("library-2020-01-01T12-00-00.db-wal"), "x").unwrap();
        fs::write(b.dir().join("notes.db"), "mine").unwrap();
        b.set_keep(3).unwrap();
        let made = b.create(&conn).unwrap();
        let names: Vec<_> = b.list().unwrap().into_iter().map(|i| i.name).collect();
        assert_eq!(
            names,
            [
                made.name.as_str(),
                "library-2020-01-05T12-00-00.db",
                "library-2020-01-04T12-00-00.db"
            ]
        );
        assert!(b.dir().join("notes.db").exists());
        assert_eq!(fs::read_dir(b.dir()).unwrap().count(), 4);
    }

    #[test]
    fn many_backups_in_one_day_keep_the_earlier_days() {
        let (_dir, b, conn) = setup();
        for day in 1..=5 {
            fake(&b.dir(), day);
        }
        b.set_keep(3).unwrap();
        let made: Vec<_> = (0..10).map(|_| b.create(&conn).unwrap().name).collect();
        let names: Vec<_> = b.list().unwrap().into_iter().map(|i| i.name).collect();
        assert_eq!(
            names,
            [
                made[9].as_str(),
                made[8].as_str(),
                made[7].as_str(),
                "library-2020-01-05T12-00-00.db",
                "library-2020-01-04T12-00-00.db"
            ]
        );
    }

    #[test]
    fn refuses_a_database_from_another_program() {
        let (_dir, b, mut conn) = setup();
        add(&conn, "Saga");
        fs::create_dir_all(b.dir()).unwrap();
        let name = "library-2020-01-01T12-00-00.db";
        let other = Connection::open(b.dir().join(name)).unwrap();
        // Right file name and version, and even a table with a familiar name.
        other
            .execute_batch("CREATE TABLE products (title TEXT)")
            .unwrap();
        other
            .pragma_update(None, "user_version", db::latest_schema_version())
            .unwrap();
        drop(other);
        let error = b.restore(&mut conn, name, false).unwrap_err().to_string();
        assert!(error.contains("no es una copia de esta app"), "{error}");
        assert_eq!(titles(&conn), ["Saga"]);
        assert_eq!(b.list().unwrap().len(), 1); // not even a safety copy
    }

    #[test]
    fn backs_up_before_the_schema_changes() {
        let (_dir, b, conn) = setup();
        add(&conn, "Saga");
        assert!(b.create_before_upgrade().unwrap().is_none());
        let old = db::latest_schema_version() - 1;
        conn.pragma_update(None, "user_version", old).unwrap();
        let made = b.create_before_upgrade().unwrap().unwrap();
        let copy = Connection::open(b.dir().join(made.name)).unwrap();
        assert_eq!(db::schema_version(&copy).unwrap(), old);
        assert_eq!(titles(&copy), ["Saga"]);
    }

    #[test]
    fn automatic_backups_are_hours_apart() {
        let (_dir, b, conn) = setup();
        fake(&b.dir(), 1);
        assert!(b.create_if_due(&conn).unwrap().is_some());
        assert!(b.create_if_due(&conn).unwrap().is_none());
    }

    #[test]
    fn restore_brings_data_back_and_saves_the_current_data_first() {
        let (_dir, b, mut conn) = setup();
        b.set_keep(1).unwrap();
        add(&conn, "Saga");
        let old = b.create(&conn).unwrap();
        add(&conn, "Akira");

        let safety = b.restore(&mut conn, &old.name, false).unwrap();
        assert_eq!(titles(&conn), ["Saga"]);
        let copy = Connection::open(b.dir().join(&safety.name)).unwrap();
        assert_eq!(titles(&copy), ["Saga", "Akira"]);
        // The database still works as before: WAL, foreign keys, writes.
        let mode: String = conn
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        let keys: bool = conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert_eq!((mode.as_str(), keys), ("wal", true));
        add(&conn, "Maus");
        assert_eq!(titles(&conn), ["Saga", "Maus"]);
    }

    #[test]
    fn restores_a_backup_from_an_older_version() {
        let (_dir, b, mut conn) = setup();
        fs::create_dir_all(b.dir()).unwrap();
        let name = "library-2020-01-01T12-00-00.db";
        let old = Connection::open(b.dir().join(name)).unwrap();
        old.execute_batch(include_str!("../db/migrations/0001_init.sql"))
            .unwrap();
        old.pragma_update(None, "user_version", 1).unwrap();
        add(&old, "Maus");
        drop(old);

        b.restore(&mut conn, name, false).unwrap();
        assert_eq!(titles(&conn), ["Maus"]);
        assert_eq!(
            db::schema_version(&conn).unwrap(),
            db::latest_schema_version()
        );
    }

    #[test]
    fn refuses_bad_backups_and_changes_nothing() {
        let (_dir, b, mut conn) = setup();
        add(&conn, "Saga");
        let damaged = fake(&b.dir(), 1);
        assert!(b.restore(&mut conn, &damaged, false).is_err());

        let newer = "library-2020-01-02T12-00-00.db";
        let other = Connection::open(b.dir().join(newer)).unwrap();
        other.pragma_update(None, "user_version", 9999).unwrap();
        drop(other);
        assert!(b.restore(&mut conn, newer, false).is_err());

        assert!(b.restore(&mut conn, "../library.db", false).is_err());
        assert_eq!(titles(&conn), ["Saga"]);
        assert_eq!(b.list().unwrap().len(), 2); // no safety copy for a refused restore
    }

    #[test]
    fn copies_to_a_second_folder_and_restores_from_it() {
        let (dir, b, mut conn) = setup();
        let usb = dir.0.join("usb");
        fs::create_dir_all(&usb).unwrap();
        b.set_extra_dir(Some(usb.clone())).unwrap();
        add(&conn, "Saga");
        let made = b.create(&conn).unwrap();
        assert!(usb.join(&made.name).exists());

        // A new computer: only the drive has the backup.
        fs::remove_file(b.dir().join(&made.name)).unwrap();
        add(&conn, "Akira");
        assert!(b.list().unwrap()[0].in_extra);
        let safety = b.restore(&mut conn, &made.name, true).unwrap();
        assert_eq!(titles(&conn), ["Saga"]);
        assert_ne!(safety.name, made.name); // the drive still has the one restored
        let last = b.settings().extra_at;
        assert!(last.is_some());

        // Unplugged: the backup is still made, with a warning.
        fs::remove_dir_all(&usb).unwrap();
        let made = b.create(&conn).unwrap();
        assert!(made.extra_error.unwrap().contains("no está conectada"));
        assert_eq!(b.settings().extra_at, last); // still known while it is unplugged
        assert!(!usb.exists());
    }

    #[test]
    fn settings_survive_and_are_checked() {
        let (_dir, b, _conn) = setup();
        assert_eq!(b.settings(), Settings::default());
        assert!(b.set_keep(0).is_err());
        assert!(b.set_extra_dir(Some(b.dir())).is_err());
        b.set_keep(30).unwrap();
        assert_eq!(b.settings().keep, 30);
        fs::write(b.settings_file(), "not json").unwrap();
        assert_eq!(b.settings(), Settings::default());
    }

    #[test]
    fn reads_dates_only_from_backup_names() {
        assert_eq!(
            created_at("library-2026-12-14T03-11-55.db").as_deref(),
            Some("2026-12-14 03:11:55")
        );
        assert!(created_at("library-2026-12-14T03-11-55-2.db").is_some());
        for name in [
            "library.db",
            "library-2026-12-14.db",
            "library-2026-12-14T03-11-55-.db",
            "library-2026-12-14T03-11-55.db.part",
            "library-2026-12-14T03-11-55.db-wal",
        ] {
            assert_eq!(created_at(name), None, "{name}");
        }
    }
}
