//! Online mode on this PC (decision 0009, plan in `docs/arquitectura-2-pcs.md`). Off by default.
//!
//! - Reads use the PC's copy, less the sales still in its queue (sales rule 14).
//! - A sale goes into the queue (`library_db::outbox`) and comes back at once.
//! - Any other change sends the queue first (rule 15), then goes to the server, then downloads what changed.
//!   Without a connection it fails and saves nothing.
//! - A thread sends the queue and downloads changes every few seconds, and right after a sale.
//!
//! The database lock is never held while talking to the server: reads and sales never wait for the network.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::Db;
use crate::db::error::{Error, Result};
use crate::db::mirror::{self, Page};
use crate::db::{handle, outbox, reports, sales};

/// The app's version: the server must run the same one (`server/src/lib.rs`).
const VERSION: &str = env!("CARGO_PKG_VERSION");
const CONFIG_FILE: &str = "online.json";
/// How often the queue is sent and changes downloaded.
const SYNC_EVERY: Duration = Duration::from_secs(5);
/// Another PC that hasn't synced for this long may have sales not sent yet (stock rule 14).
const STALE_MINUTES: i64 = 10;

pub const OFFLINE: &str = "Sin conexión. Esto se puede hacer cuando vuelva internet.";
pub const UNKNOWN: &str = "Se cortó la conexión y no se sabe si el cambio llegó al servidor. Cuando vuelva \
     internet, revisarlo antes de hacerlo de nuevo.";
/// Longest wait for the answer to a change or a sale. Downloads may take longer.
const WRITE_TIMEOUT: Duration = Duration::from_secs(15);
/// Tries of a change whose answer got lost, with the same id: the server makes it once.
const WRITE_TRIES: u32 = 3;
/// After a whole download that failed, wait this long before trying again, so the counter isn't stalled.
const FULL_RETRY_AFTER: Duration = Duration::from_secs(60);

/// This PC's choice, kept in `online.json` next to the database. Not in the database: restoring a backup
/// must not change the mode or the token.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    pub online: bool,
    pub server_url: Option<String>,
    pub device_name: Option<String>,
    /// From pairing. Sent as `Authorization: Bearer`.
    pub token: Option<String>,
}

/// What went wrong talking to the server.
#[derive(Debug)]
enum Net {
    /// No answer, and the request never left: no internet, or the server is down.
    Offline(String),
    /// The request may have reached the server, but no answer came back.
    Unknown(String),
    /// 426: the PC and the server run different versions.
    Version(String),
    /// 401: the token isn't valid any more.
    Unpaired(String),
    /// 422: a sale the server can't save. Sending it again won't help (sales rule 27).
    Problem(String),
    /// Any other answer with an error: a rule said no, or the server failed.
    Refused(String),
}

impl Net {
    fn message(&self) -> &str {
        match self {
            Net::Offline(_) => OFFLINE,
            Net::Unknown(_) => UNKNOWN,
            Net::Version(m) | Net::Unpaired(m) | Net::Problem(m) | Net::Refused(m) => m,
        }
    }
}

impl From<Net> for Error {
    fn from(n: Net) -> Self {
        Error::Invalid(n.message().to_string())
    }
}

/// What the screen shows about the connection.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    pub online: bool,
    pub paired: bool,
    pub server_url: Option<String>,
    pub device_name: Option<String>,
    /// The last talk with the server worked.
    pub connected: bool,
    /// When this PC last finished a sync (UTC).
    pub last_sync_at: Option<String>,
    pub pending: i64,
    pub problems: i64,
    /// What went wrong the last time, in Spanish.
    pub error: Option<String>,
    /// The server runs another version: the app must be updated. The queue waits.
    pub update_needed: bool,
    /// The other paired PCs, and when each last synced (stock rule 14).
    pub others: Vec<OtherPc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OtherPc {
    pub name: String,
    pub last_sync_at: Option<String>,
    /// Not synced for 10 minutes or more, or never: it may have sales not sent yet (stock rule 14).
    pub stale: bool,
}

pub struct Online {
    dir: PathBuf,
    config: Mutex<Config>,
    /// One conversation with the server at a time: the sync thread and a change from the screen.
    net: Mutex<()>,
    status: Mutex<Status>,
    wake: (Mutex<bool>, Condvar),
    agent: ureq::Agent,
    /// When a whole download last failed.
    full_failed: Mutex<Option<std::time::Instant>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing here is left half-done by a panic: the database rolls back, the rest is plain values.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Online {
    pub fn new(dir: PathBuf) -> Self {
        let config = read_config(&dir).unwrap_or_else(|e| {
            log::error!("online.json: {e}");
            Config::default()
        });
        // ring is deprecated in rustls only for lacking post-quantum key exchange. aws-lc-rs would need
        // cmake and NASM to build on Windows.
        #[allow(deprecated)]
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::Rustls)
                    .unversioned_rustls_crypto_provider(crypto)
                    .build(),
            )
            .build()
            .new_agent();
        Online {
            dir,
            config: Mutex::new(config),
            net: Mutex::new(()),
            status: Mutex::new(Status::default()),
            wake: (Mutex::new(false), Condvar::new()),
            agent,
            full_failed: Mutex::new(None),
        }
    }

    pub fn is_online(&self) -> bool {
        lock(&self.config).online
    }

    fn config(&self) -> Config {
        lock(&self.config).clone()
    }

    fn save(&self, config: Config) -> Result<()> {
        let path = self.dir.join(CONFIG_FILE);
        let tmp = self.dir.join(format!("{CONFIG_FILE}.tmp"));
        let text =
            serde_json::to_string_pretty(&config).map_err(|e| Error::Invalid(e.to_string()))?;
        // Written whole or not at all.
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
        *lock(&self.config) = config;
        Ok(())
    }

    /// Run a command: on the database in Local mode, or as online mode says.
    pub fn call(&self, db: &Db, name: &str, args: Value) -> Result<Value> {
        if !self.is_online() {
            return handle::handle(&db.conn(), name, args);
        }
        if handle::is_read(name) {
            let conn = db.conn();
            let mut value = match name {
                // Added up with the queue, not after it (reports rules 5 and 15).
                "sales_by_month" => {
                    let a: handle::Year = handle::parse(name, args.clone())?;
                    handle::to_json(reports::sales_by_month_with_queue(&conn, a.year)?)?
                }
                "best_sellers" => {
                    let of = handle::parse(name, args.clone())?;
                    handle::to_json(reports::best_sellers_with_queue(&conn, of)?)?
                }
                _ => handle::handle(&conn, name, args.clone())?,
            };
            match name {
                "sales_for_day" => {
                    let day = args.get("day").and_then(Value::as_str);
                    prepend(&mut value, outbox::pending_sales(&conn, day)?)?;
                }
                "recent_sales" => prepend(&mut value, outbox::pending_sales(&conn, None)?)?,
                _ => outbox::subtract_queued(&conn, &mut value)?,
            }
            return Ok(value);
        }
        if name == "create_sale" {
            #[derive(Deserialize)]
            struct Queue {
                sale: sales::NewSale,
                #[serde(default)]
                allow_short: bool,
            }
            let conn = db.conn();
            // Checked again with the database held: `go_local` holds it too, so a sale never lands in the
            // queue of a PC that just went back to Local.
            if !self.is_online() {
                return handle::handle(&conn, name, args);
            }
            let q: Queue = serde_json::from_value(args)
                .map_err(|e| Error::Invalid(format!("Datos inválidos para create_sale: {e}")))?;
            let sale = outbox::queue_sale(&conn, q.sale, q.allow_short)?;
            drop(conn);
            self.wake();
            return serde_json::to_value(sale).map_err(|e| Error::Invalid(e.to_string()));
        }
        // Any other change goes to the server, after the queue (sales rule 15).
        let _net = lock(&self.net);
        // Read once the network is ours: the PC may have gone back to Local while this waited.
        let config = self.config();
        if !config.online {
            return handle::handle(&db.conn(), name, args);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let path = format!("/api/{name}");
        let result = self.send_queue(db, &config).and_then(|()| {
            let mut tries = 1;
            loop {
                match self.request(&config, "POST", &path, Some(&args), Some(&id)) {
                    Err(Net::Unknown(_)) if tries < WRITE_TRIES => {
                        tries += 1;
                        std::thread::sleep(Duration::from_secs(1));
                    }
                    other => break other,
                }
            }
        });
        match result {
            Ok(value) => {
                // The copy shows the change right away. If this fails, the next sync does it.
                let _ = self.download(db, &config);
                self.update_status(db, Ok(()));
                Ok(value)
            }
            Err(e) => {
                let message = e.message().to_string();
                // A rule saying no is not a connection problem.
                if !matches!(e, Net::Refused(_)) {
                    self.update_status(db, Err(e));
                }
                Err(Error::Invalid(message))
            }
        }
    }

    /// Wake the sync thread now, for a sale just queued.
    pub fn wake(&self) {
        *lock(&self.wake.0) = true;
        self.wake.1.notify_one();
    }

    /// Send the queue and download changes every few seconds. Never returns.
    pub fn run(&self, db: &Db) {
        loop {
            {
                let woken = lock(&self.wake.0);
                let (mut woken, _) = self
                    .wake
                    .1
                    .wait_timeout_while(woken, SYNC_EVERY, |w| !*w)
                    .unwrap_or_else(|e| e.into_inner());
                *woken = false;
            }
            self.sync_now(db);
        }
    }

    /// Send the queue, download changes and see how the other PCs are. Nothing in Local mode.
    pub fn sync_now(&self, db: &Db) {
        let config = self.config();
        if !config.online || config.token.is_none() {
            return;
        }
        let _net = lock(&self.net);
        // The PC may have gone back to Local while this waited: its data is its own now.
        if !self.is_online() {
            return;
        }
        let result = self
            .send_queue(db, &config)
            .and_then(|()| self.download(db, &config))
            .and_then(|()| self.fetch_others(&config));
        self.update_status(db, result);
    }

    fn update_status(&self, db: &Db, result: std::result::Result<(), Net>) {
        if !self.is_online() {
            return;
        }
        // The database before the status, never the other way round (see `status`).
        let now: Option<String> = db
            .conn()
            .query_row("SELECT datetime('now')", [], |r| r.get(0))
            .ok();
        let mut s = lock(&self.status);
        match result {
            Ok(()) => {
                s.connected = true;
                s.error = None;
                s.update_needed = false;
                s.last_sync_at = now;
            }
            Err(e) => {
                if let Net::Offline(detail) | Net::Unknown(detail) = &e {
                    log::warn!("sync: {detail}");
                }
                s.connected = !matches!(e, Net::Offline(_) | Net::Unknown(_));
                s.update_needed = matches!(e, Net::Version(_));
                s.error = Some(e.message().to_string());
            }
        }
    }

    pub fn status(&self, db: &Db) -> Result<Status> {
        let config = self.config();
        // A copy of the status first: never the database while holding the status (see `update_status`).
        let mut s = lock(&self.status).clone();
        let conn = db.conn();
        let counts = outbox::counts(&conn)?;
        for pc in &mut s.others {
            pc.stale = match &pc.last_sync_at {
                None => true,
                Some(at) => conn.query_row(
                    "SELECT ?1 < datetime('now', ?2)",
                    rusqlite::params![at, format!("-{STALE_MINUTES} minutes")],
                    |r| r.get(0),
                )?,
            };
        }
        drop(conn);
        s.online = config.online;
        s.paired = config.token.is_some();
        s.server_url = config.server_url;
        s.device_name = config.device_name;
        s.pending = counts.pending;
        s.problems = counts.problems;
        Ok(s)
    }

    /// Send the queue in order. A sale the server can't save is set aside and the rest go on (rule 27).
    fn send_queue(&self, db: &Db, config: &Config) -> std::result::Result<(), Net> {
        loop {
            let next = {
                let conn = db.conn();
                let next = outbox::next_pending(&conn).map_err(local)?;
                let now: Option<String> = conn
                    .query_row("SELECT datetime('now')", [], |r| r.get(0))
                    .ok();
                next.map(|n| (n, now))
            };
            let Some(((id, mut sale), now)) = next else {
                return Ok(());
            };
            // The server compares this with its own clock (rule 26).
            if let Some(now) = now {
                sale.sent_at = now;
            }
            let body = serde_json::to_value(&sale).map_err(|e| Net::Refused(e.to_string()))?;
            match self.request(config, "POST", "/api/send_sale", Some(&body), None) {
                Ok(saved) => {
                    let sale_id = saved.get("id").and_then(Value::as_i64).unwrap_or(0);
                    outbox::mark_sent(&db.conn(), id, sale_id).map_err(local)?;
                }
                Err(Net::Problem(why)) => {
                    outbox::mark_problem(&db.conn(), id, &why).map_err(local)?;
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Download what changed into the copy. Everything again when the copy is new, the server is another
    /// one, or the changes don't fit (they always fit on a whole copy).
    fn download(&self, db: &Db, config: &Config) -> std::result::Result<(), Net> {
        let state = mirror::state(&db.conn()).map_err(local)?;
        let since = state.as_ref().map_or(0, |s| s.1);
        let pages = self.pages(config, since)?;
        if let Some((epoch, _)) = &state
            && *epoch != pages[0].epoch
        {
            // A server rebuilt from a PC's copy: it gets this PC's sales of the last 30 days again, and the
            // copy is downloaded whole.
            {
                let conn = db.conn();
                outbox::resend_recent(&conn).map_err(local)?;
                mirror::reset(&conn).map_err(local)?;
            }
            self.send_queue(db, config)?;
            return self.download_all(db, config);
        }
        let applied = mirror::apply(&db.conn(), &pages, state.is_none());
        if let Err(e) = applied {
            if state.is_none() {
                return Err(local(e));
            }
            let recent = lock(&self.full_failed).is_some_and(|at| at.elapsed() < FULL_RETRY_AFTER);
            if recent {
                return Err(local(e));
            }
            log::warn!("sync: changes didn't fit ({e}); downloading everything");
            mirror::reset(&db.conn()).map_err(local)?;
            return self.download_all(db, config);
        }
        let _ = outbox::forget_old(&db.conn());
        Ok(())
    }

    fn download_all(&self, db: &Db, config: &Config) -> std::result::Result<(), Net> {
        let pages = self.pages(config, 0)?;
        let applied = mirror::apply(&db.conn(), &pages, true).map_err(local);
        *lock(&self.full_failed) = applied.is_err().then(std::time::Instant::now);
        applied
    }

    /// Every page of changes after `since`.
    fn pages(&self, config: &Config, since: i64) -> std::result::Result<Vec<Page>, Net> {
        let mut since = since;
        let mut pages = Vec::new();
        loop {
            let v = self.request(
                config,
                "GET",
                &format!("/api/changes?since={since}"),
                None,
                None,
            )?;
            let page: Page = serde_json::from_value(v)
                .map_err(|e| Net::Refused(format!("Respuesta rara del servidor: {e}")))?;
            since = page.next;
            let more = page.more;
            pages.push(page);
            if !more {
                return Ok(pages);
            }
        }
    }

    fn fetch_others(&self, config: &Config) -> std::result::Result<(), Net> {
        let v = self.request(config, "GET", "/api/devices", None, None)?;
        let others = v
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d.get("this_pc") != Some(&Value::Bool(true)))
            .map(|d| OtherPc {
                name: d
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                last_sync_at: d
                    .get("last_sync_at")
                    .and_then(Value::as_str)
                    .map(String::from),
                stale: true,
            })
            .collect();
        lock(&self.status).others = others;
        Ok(())
    }

    fn request(
        &self,
        config: &Config,
        method: &str,
        path: &str,
        body: Option<&Value>,
        request_id: Option<&str>,
    ) -> std::result::Result<Value, Net> {
        let base = config
            .server_url
            .as_deref()
            .ok_or_else(|| Net::Unpaired("Esta PC no está emparejada con un servidor".into()))?;
        let url = format!("{base}{path}");
        let token = config.token.as_deref().unwrap_or("");
        let auth = format!("Bearer {token}");
        let sent = match method {
            "GET" => self
                .agent
                .get(&url)
                .header("x-app-version", VERSION)
                .header("authorization", &auth)
                .call(),
            _ => self
                .agent
                .post(&url)
                // A change is small: no need to keep the counter waiting a minute per try.
                .config()
                .timeout_global(Some(WRITE_TIMEOUT))
                .build()
                .header("x-app-version", VERSION)
                .header("authorization", &auth)
                .header("x-request-id", request_id.unwrap_or(""))
                .send_json(body.unwrap_or(&json!({}))),
        };
        let mut response = sent.map_err(|e| match e {
            // It never left this PC.
            ureq::Error::ConnectionFailed
            | ureq::Error::HostNotFound
            | ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) => {
                Net::Offline(e.to_string())
            }
            ureq::Error::Io(ref io)
                if matches!(
                    io.kind(),
                    std::io::ErrorKind::ConnectionRefused
                        | std::io::ErrorKind::NetworkUnreachable
                        | std::io::ErrorKind::HostUnreachable
                        | std::io::ErrorKind::AddrNotAvailable
                ) =>
            {
                Net::Offline(e.to_string())
            }
            e => Net::Unknown(e.to_string()),
        })?;
        let status = response.status().as_u16();
        let read: std::result::Result<Value, _> = response.body_mut().read_json();
        if (200..300).contains(&status) {
            // The change was made; only its answer got cut.
            return read.map_err(|e| Net::Unknown(format!("respuesta incompleta: {e}")));
        }
        // An error page that isn't ours (a proxy's, say) still says what kind of error it is.
        let message = read
            .ok()
            .as_ref()
            .and_then(|v| v.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("El servidor respondió con un error")
            .to_string();
        Err(match status {
            401 => Net::Unpaired(message),
            422 => Net::Problem(message),
            426 => Net::Version(message),
            // A proxy in front of the server: it may or may not have reached it.
            502..=504 => Net::Unknown(message),
            _ => Net::Refused(message),
        })
    }

    /// Pair this PC with a server, with a one-time code from whoever runs it. The mode doesn't change.
    pub fn pair(&self, server_url: &str, device_name: &str, code: &str) -> Result<()> {
        let url = server_url_ok(server_url)?;
        let config = Config {
            server_url: Some(url.clone()),
            ..self.config()
        };
        if config.online {
            return Err(Error::Invalid(
                "Para emparejar otra vez, primero hay que volver a modo Local".into(),
            ));
        }
        let _net = lock(&self.net);
        let body = json!({ "code": code, "name": device_name.trim() });
        let paired = self
            .request(&config, "POST", "/api/pair", Some(&body), None)
            .map_err(Error::from)?;
        let token = paired
            .get("token")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Invalid("El servidor no mandó la clave".into()))?;
        self.save(Config {
            online: false,
            server_url: Some(url),
            device_name: Some(device_name.trim().to_string()),
            token: Some(token.to_string()),
        })
    }

    /// Switch this PC to online mode. Its data is replaced by the server's, after a backup (plan: "Pasar de
    /// Local a En línea"). Needs the connection; if anything fails, the PC stays in Local mode as it was.
    pub fn go_online(&self, db: &Db, backup: impl FnOnce() -> Result<()>) -> Result<()> {
        let config = self.config();
        if config.token.is_none() {
            return Err(Error::Invalid("Primero hay que emparejar esta PC".into()));
        }
        if config.online {
            return Ok(());
        }
        let _net = lock(&self.net);
        // The server first: without a connection, nothing changes, not even a new backup.
        let pages = self.pages(&config, 0).map_err(Error::from)?;
        backup()?;
        {
            let conn = db.conn();
            mirror::apply(&conn, &pages, true)?;
            // Sales confirmed by a server this PC used before aren't in this copy.
            outbox::forget_sent(&conn)?;
        }
        let _ = self.fetch_others(&config);
        self.save(Config {
            online: true,
            ..config
        })?;
        self.update_status(db, Ok(()));
        Ok(())
    }

    /// Back to Local mode: the copy becomes this PC's own data. Only with an empty queue, so no sale is left
    /// unsent.
    pub fn go_local(&self, db: &Db) -> Result<()> {
        let _net = lock(&self.net);
        // Held until the mode changes: a sale can't slip into the queue in between (see `call`).
        let conn = db.conn();
        let counts = outbox::counts(&conn)?;
        if counts.pending + counts.problems > 0 {
            return Err(Error::Invalid(
                "Hay ventas por enviar o con problema. Primero tienen que llegar al servidor."
                    .into(),
            ));
        }
        self.save(Config {
            online: false,
            ..self.config()
        })?;
        drop(conn);
        *lock(&self.status) = Status::default();
        Ok(())
    }

    pub fn retry(&self, db: &Db, id: i64) -> Result<()> {
        outbox::retry(&db.conn(), id)?;
        self.wake();
        Ok(())
    }
}

/// Errors of this PC's own database during a sync.
fn local(e: Error) -> Net {
    Net::Refused(e.to_string())
}

fn prepend(value: &mut Value, pending: Vec<sales::Sale>) -> Result<()> {
    if pending.is_empty() {
        return Ok(());
    }
    let Value::Array(list) = value else {
        return Ok(());
    };
    let mut all: Vec<Value> = pending
        .into_iter()
        .map(|s| serde_json::to_value(s).map_err(|e| Error::Invalid(e.to_string())))
        .collect::<Result<_>>()?;
    all.append(list);
    *list = all;
    Ok(())
}

fn read_config(dir: &Path) -> Result<Config> {
    let path = dir.join(CONFIG_FILE);
    if !path.exists() {
        return Ok(Config::default());
    }
    serde_json::from_str(&std::fs::read_to_string(path)?).map_err(|e| Error::Invalid(e.to_string()))
}

/// The server's address, without a trailing slash. HTTPS, except on this same PC for tests: the token and
/// the shop's data travel in every request.
fn server_url_ok(url: &str) -> Result<String> {
    let url = url.trim().trim_end_matches('/').to_string();
    let local = ["http://127.0.0.1", "http://localhost"].iter().any(|p| {
        url == *p || url.starts_with(&format!("{p}:")) || url.starts_with(&format!("{p}/"))
    });
    if url.starts_with("https://") && url.len() > "https://".len() || local {
        Ok(url)
    } else {
        Err(Error::Invalid(
            "La dirección del servidor tiene que empezar con https://".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_this_pc() {
        assert_eq!(
            server_url_ok(" https://tienda.example.com/ ").unwrap(),
            "https://tienda.example.com"
        );
        assert!(server_url_ok("http://127.0.0.1:8080").is_ok());
        assert!(server_url_ok("http://localhost").is_ok());
        for bad in [
            "http://tienda.example.com",
            "https://",
            "tienda",
            "http://localhost.evil.com",
        ] {
            assert!(server_url_ok(bad).is_err(), "{bad}");
        }
    }
}

/// The app against a real server on 127.0.0.1.
#[cfg(test)]
mod against_a_server {
    use super::*;
    use crate::db;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Server {
        url: String,
        shared: library_server::Shared,
        rt: tokio::runtime::Runtime,
    }

    impl Server {
        fn start() -> Server {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let conn = db::open_in_memory().unwrap();
            library_server::setup(&conn).unwrap();
            let shared = library_server::Server::new(conn);
            let listener = rt
                .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
                .unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let app = library_server::router(Arc::clone(&shared));
            rt.spawn(async move { axum::serve(listener, app).await.unwrap() });
            Server { url, shared, rt }
        }

        fn db<T: Send + 'static>(
            &self,
            f: impl FnOnce(&rusqlite::Connection) -> T + Send + 'static,
        ) -> T {
            self.rt
                .block_on(self.shared.with_db(move |c| Ok(f(c))))
                .unwrap()
        }

        fn code(&self) -> String {
            self.db(|c| library_server::pairing::new_code(c).unwrap())
        }
    }

    /// A PC with its own folder and database, in Local mode.
    fn pc() -> (Online, Db, PathBuf) {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "libsys-online-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let conn = db::open(&dir.join("library.db")).unwrap();
        (Online::new(dir.clone()), Db(Mutex::new(conn)), dir)
    }

    fn product(title: &str, price: i64, stock: i64) -> Value {
        json!({ "product": {
            "kind": "comic", "isbn": null, "barcode": null, "title": title,
            "contributors": [], "publisher": null, "series": null, "issue_number": null,
            "volume": null, "series_total": null, "edition": null, "variant": null,
            "format": null, "pages": null, "release_date": null, "is_preorder": false,
            "price_cents": price, "tag_ids": [], "initial_stock": stock
        }})
    }

    fn sale(request_id: &str, id: i64, allow_short: bool) -> Value {
        json!({
            "sale": { "items": [{ "product_id": id, "qty": 1 }], "payment_method": "cash",
                      "request_id": request_id },
            "allow_short": allow_short,
        })
    }

    fn stock(online: &Online, db: &Db, id: i64) -> i64 {
        online
            .call(db, "product_detail", json!({ "id": id }))
            .unwrap()["stock_qty"]
            .as_i64()
            .unwrap()
    }

    const R1: &str = "7f1c2e0a-0d3b-4b8e-9a51-2f6c1d9e4b10";
    const R2: &str = "0b6a1f3e-52c4-4d7a-8e90-c13f5a2d7e64";
    const R3: &str = "5d2e8c41-9a7b-4f63-b0e2-7c1a3f9d6e85";

    #[test]
    fn a_pc_goes_online_sells_offline_and_catches_up() {
        let srv = Server::start();
        let id = srv.db(|c| {
            handle::handle(c, "create_product", product("Saga 1", 1500, 1)).unwrap()["id"]
                .as_i64()
                .unwrap()
        });
        let (online, db, dir) = pc();
        online
            .call(&db, "create_product", product("Solo en esta PC", 100, 1))
            .unwrap();

        // Pairing keeps the PC in Local mode; going online replaces its data with the server's.
        assert!(online.pair("http://example.com", "Mostrador", "x").is_err());
        online.pair(&srv.url, "Mostrador", &srv.code()).unwrap();
        assert!(!online.is_online());
        let mut backed_up = false;
        online
            .go_online(&db, || {
                backed_up = true;
                Ok(())
            })
            .unwrap();
        assert!(backed_up && online.is_online());
        let found = online
            .call(&db, "search_products", json!({ "query": "" }))
            .unwrap();
        assert_eq!(found["total"], 1);
        assert_eq!(found["items"][0]["title"], "Saga 1");
        // The mode survives a restart: it lives in online.json.
        assert!(Online::new(dir.clone()).is_online());

        // A sale waits in the queue; the copy less the queue shows 0.
        let s = online
            .call(&db, "create_sale", sale(R1, id, false))
            .unwrap();
        assert_eq!(
            (s["pending"].clone(), s["id"].clone()),
            (json!(true), json!(0))
        );
        assert_eq!(stock(&online, &db, id), 0);
        let today: String = db
            .conn()
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))
            .unwrap();
        let day = online
            .call(&db, "sales_for_day", json!({ "day": today }))
            .unwrap();
        assert_eq!(day[0]["pending"], true);
        // No more in the copy: the clerk is asked first (sales rule 14).
        let err = online
            .call(&db, "create_sale", sale(R2, id, false))
            .unwrap_err();
        assert_eq!(err.to_string(), outbox::SHORT_STOCK);
        online.call(&db, "create_sale", sale(R2, id, true)).unwrap();
        assert_eq!(online.status(&db).unwrap().pending, 2);
        // The month counts the queue too (reports rule 5), and each sale once after it is sent.
        let this_month = || {
            let (year, month): (i32, usize) =
                (today[..4].parse().unwrap(), today[5..7].parse().unwrap());
            let months = online
                .call(&db, "sales_by_month", json!({ "year": year }))
                .unwrap();
            let m = &months[month - 1];
            (m["sales"].clone(), m["total_cents"].clone())
        };
        assert_eq!(this_month(), (json!(2), json!(3000)));
        // So do the best sellers (reports rule 15), with the stock less the queue.
        let best = || {
            let list = online
                .call(
                    &db,
                    "best_sellers",
                    json!({ "year": today[..4].parse::<i32>().unwrap(), "month": null, "kind": null }),
                )
                .unwrap();
            assert_eq!(list.as_array().unwrap().len(), 1);
            let b = &list[0];
            (
                b["qty"].clone(),
                b["total_cents"].clone(),
                b["product"]["stock_qty"].clone(),
            )
        };
        assert_eq!(best(), (json!(2), json!(3000), json!(-1)));

        // The sync sends both; the server adds the missing copy, and the copy catches up.
        online.sync_now(&db);
        let status = online.status(&db).unwrap();
        assert!(status.connected && status.error.is_none(), "{status:?}");
        assert_eq!(status.pending, 0);
        assert_eq!(stock(&online, &db, id), 0);
        let day = online
            .call(&db, "sales_for_day", json!({ "day": today }))
            .unwrap();
        assert_eq!(day.as_array().unwrap().len(), 2);
        assert!(
            day.as_array()
                .unwrap()
                .iter()
                .all(|s| s["pending"] == false)
        );
        assert_eq!(this_month(), (json!(2), json!(3000)));
        assert_eq!(best(), (json!(2), json!(3000), json!(0)));
        let auto: i64 = srv.db(|c| {
            c.query_row(
                "SELECT count(*) FROM stock_movements WHERE reason = 'auto_adjustment'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        });
        assert_eq!(auto, 1);

        // Any other change goes to the server, and the copy shows it at once.
        let p = online
            .call(
                &db,
                "adjust_stock",
                json!({ "product_id": id, "delta": 5, "reason": "purchase", "note": null, "cost_cents": 1000 }),
            )
            .unwrap();
        assert_eq!(p["stock_qty"], 5);
        assert_eq!(stock(&online, &db, id), 5);
        // A rule's no comes back as it is, and isn't a connection problem.
        let err = online
            .call(
                &db,
                "adjust_stock",
                json!({ "product_id": id, "delta": -9, "reason": "loss", "note": null }),
            )
            .unwrap_err();
        assert!(err.to_string().starts_with("Solo hay 5"));
        assert!(online.status(&db).unwrap().connected);
        // Restoring a backup is done on the server.
        assert!(online.is_online());
        // A fair sale goes to the server, not the queue (sales, owner 2026-12-17).
        let fair = json!({ "sale": {
            "day_start": "2026-12-10 03:00:00", "items": [{ "product_id": id, "qty": 1 }],
            "payment_method": "cash", "request_id": "5d0b7c3e-1f2a-4c5b-8d6e-7f8091a2b3c4"
        }});
        let s = online.call(&db, "create_late_sale", fair.clone()).unwrap();
        assert_eq!(
            (s["pending"].clone(), s["sold_at"].clone()),
            (json!(false), json!("2026-12-10 15:00:00"))
        );
        assert_eq!(stock(&online, &db, id), 4);

        // Without a connection: only selling.
        let real = online.config();
        online
            .save(Config {
                server_url: Some("http://127.0.0.1:9".into()),
                ..real.clone()
            })
            .unwrap();
        let err = online
            .call(
                &db,
                "adjust_stock",
                json!({ "product_id": id, "delta": 1, "reason": "purchase", "note": null, "cost_cents": 1000 }),
            )
            .unwrap_err();
        assert_eq!(err.to_string(), OFFLINE);
        let err = online
            .call(
                &db,
                "create_late_sale",
                json!({ "sale": { "day_start": "2026-12-10 03:00:00",
                    "items": [{ "product_id": id, "qty": 1 }], "payment_method": "cash" } }),
            )
            .unwrap_err();
        assert_eq!(err.to_string(), OFFLINE);
        online
            .call(&db, "create_sale", sale(R3, id, false))
            .unwrap();
        online.sync_now(&db);
        let status = online.status(&db).unwrap();
        assert!(!status.connected);
        assert_eq!(status.error.as_deref(), Some(OFFLINE));
        assert_eq!(status.pending, 1);
        // Back to Local only once the queue is empty.
        assert!(online.go_local(&db).is_err());

        // The connection is back.
        online.save(real).unwrap();
        online.sync_now(&db);
        assert_eq!(online.status(&db).unwrap().pending, 0);
        assert_eq!(stock(&online, &db, id), 3);
        online.go_local(&db).unwrap();
        assert!(!online.is_online());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn going_online_without_a_connection_changes_nothing() {
        let srv = Server::start();
        let (online, db, dir) = pc();
        online.pair(&srv.url, "Mostrador", &srv.code()).unwrap();
        online
            .save(Config {
                server_url: Some("http://127.0.0.1:9".into()),
                ..online.config()
            })
            .unwrap();
        let mut backed_up = false;
        let err = online
            .go_online(&db, || {
                backed_up = true;
                Ok(())
            })
            .unwrap_err();
        assert_eq!(err.to_string(), OFFLINE);
        assert!(!backed_up && !online.is_online());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_sale_the_server_cant_save_is_set_aside_and_retried() {
        let srv = Server::start();
        let id = srv.db(|c| {
            handle::handle(c, "create_product", product("Saga 1", 1500, 5)).unwrap()["id"]
                .as_i64()
                .unwrap()
        });
        let (online, db, dir) = pc();
        online.pair(&srv.url, "Depósito", &srv.code()).unwrap();
        online.go_online(&db, || Ok(())).unwrap();
        // A product the server lost (a server rebuilt from an older copy).
        db.conn()
            .execute_batch(
                "INSERT INTO products (id, kind, title, price_cents) VALUES (99, 'comic', 'Perdido', 100)",
            )
            .unwrap();
        online.call(&db, "create_sale", sale(R1, 99, true)).unwrap();
        online
            .call(&db, "create_sale", sale(R2, id, false))
            .unwrap();
        online.sync_now(&db);
        let status = online.status(&db).unwrap();
        assert_eq!((status.pending, status.problems), (0, 1));
        let problems = outbox::problems(&db.conn()).unwrap();
        assert!(problems[0].problem.contains("no está en el catálogo"));
        // Fixed on the server by hand, then sent again.
        srv.db(|c| {
            handle::handle(c, "create_product", product("Perdido", 100, 0)).unwrap();
            c.execute("UPDATE products SET id = 99 WHERE title = 'Perdido'", [])
                .unwrap();
        });
        online.retry(&db, problems[0].queue_id).unwrap();
        online.sync_now(&db);
        let status = online.status(&db).unwrap();
        assert_eq!((status.pending, status.problems), (0, 0), "{status:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
