//! The server of online mode (decision 0009, plan in `docs/arquitectura-2-pcs.md`).
//!
//! Both PCs send it their changes and download what changed. Every write runs the same rules as the app,
//! through `library_db`. One connection behind a lock serves every request, one at a time: with two PCs that
//! is plenty, and two writes can never race (stock rule 2 is checked in code, not by the database).
//!
//! Endpoints. Every request sends `X-App-Version`; all but `pair` send `Authorization: Bearer <token>`.
//! Errors come as `{"error": "<Spanish text>"}`.
//!
//! - `POST /api/pair` `{code, name}`: trade a one-time code for a token.
//! - `GET /api/changes?since=N`: the rows changed after change number N.
//! - `GET /api/devices`: the paired PCs and when each last synced (stock rule 14).
//! - `POST /api/send_sale`: a sale from a PC's queue (sales rules 14, 16, 26 and 27). 422: it can't be saved.
//! - `POST /api/<command>`: any other command of `library_db::handle`, with its arguments as JSON. With an
//!   `x-request-id`, the same id again gets the first answer and changes nothing.

pub mod changes;
pub mod pairing;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use library_db::error::Error;
use library_db::{handle, sales};

/// The app version this server accepts: its own. Both come from `workspace.package.version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const VERSION_HEADER: &str = "x-app-version";
/// A unique id per change a PC sends to `/api/<command>`, so a change sent again is made once.
pub const REQUEST_ID_HEADER: &str = "x-request-id";
/// Changes in one page at most.
const PAGE_LIMIT: u32 = 2000;

pub struct Server {
    db: Mutex<Connection>,
}

pub type Shared = Arc<Server>;

impl Server {
    /// Wrap a database already set up with [`setup`].
    pub fn new(conn: Connection) -> Shared {
        Arc::new(Server {
            db: Mutex::new(conn),
        })
    }

    /// Run `f` with the database, off the async threads.
    pub async fn with_db<T, F>(self: &Shared, f: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T, ApiError> + Send + 'static,
    {
        let server = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            // A panic in an earlier request rolled its transaction back, so the connection is fine.
            let conn = server.db.lock().unwrap_or_else(|e| e.into_inner());
            f(&conn)
        })
        .await
        .map_err(|e| {
            eprintln!("request task failed: {e}");
            ApiError::internal()
        })?
    }
}

/// Bring a database up to date and add what the server needs. Safe to run on every start.
pub fn setup(conn: &Connection) -> library_db::error::Result<()> {
    library_db::prepare(conn)?;
    changes::setup(conn)
}

pub fn router(server: Shared) -> Router {
    Router::new()
        .route("/api/pair", post(pair))
        .route("/api/changes", get(changes_since))
        .route("/api/devices", get(devices))
        .route("/api/send_sale", post(send_sale))
        .route("/api/{command}", post(command))
        .with_state(server)
}

/// `bytes` random bytes, as hex.
pub(crate) fn random_hex(bytes: usize) -> library_db::error::Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| Error::Invalid(format!("Sin azar del sistema: {e}")))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        ApiError {
            status,
            message: message.into(),
        }
    }

    fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falló el servidor. Probar de nuevo en un rato.",
        )
    }
}

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        match e {
            Error::Invalid(m) => Self::new(StatusCode::BAD_REQUEST, m),
            Error::NotFound => Self::new(StatusCode::NOT_FOUND, Error::NotFound.to_string()),
            e => {
                eprintln!("database error: {e}");
                Self::internal()
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, axum::Json(json!({ "error": self.message }))).into_response()
    }
}

type ApiResult = Result<axum::Json<Value>, ApiError>;

fn to_json<T: serde::Serialize>(value: T) -> ApiResult {
    serde_json::to_value(value)
        .map(axum::Json)
        .map_err(|e| ApiError::from(Error::Invalid(e.to_string())))
}

/// The PC and the server must run the same version: the same rules and the same schema.
fn check_version(headers: &HeaderMap) -> Result<(), ApiError> {
    let theirs = headers
        .get(VERSION_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if theirs == VERSION {
        return Ok(());
    }
    Err(ApiError::new(
        StatusCode::UPGRADE_REQUIRED,
        format!(
            "La app ({}) y el servidor ({VERSION}) tienen versiones distintas. Actualizar la app. Las ventas por \
             enviar esperan: no se pierden.",
            if theirs.is_empty() {
                "sin versión"
            } else {
                theirs
            }
        ),
    ))
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(|t| t.trim().to_string())
}

/// Check the version and the token, then run `f` with the database and the PC's id.
async fn authed<T, F>(server: &Shared, headers: &HeaderMap, f: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce(&Connection, i64) -> Result<T, ApiError> + Send + 'static,
{
    check_version(headers)?;
    let token = bearer(headers);
    server
        .with_db(move |conn| {
            let device = match token {
                Some(t) if !t.is_empty() => pairing::device_for(conn, &t)?,
                _ => None,
            };
            let Some(device) = device else {
                return Err(ApiError::new(
                    StatusCode::UNAUTHORIZED,
                    "Esta PC no está emparejada con el servidor. Emparejarla en Conexión.",
                ));
            };
            f(conn, device)
        })
        .await
}

/// Parse a JSON body. An empty body is `{}`.
fn body<T: DeserializeOwned>(what: &str, bytes: &Bytes) -> Result<T, ApiError> {
    let value: Value = if bytes.iter().all(u8::is_ascii_whitespace) {
        json!({})
    } else {
        serde_json::from_slice(bytes).map_err(|e| {
            ApiError::from(Error::Invalid(format!("Datos inválidos para {what}: {e}")))
        })?
    };
    serde_json::from_value(value)
        .map_err(|e| ApiError::from(Error::Invalid(format!("Datos inválidos para {what}: {e}"))))
}

#[derive(Deserialize)]
struct PairRequest {
    code: String,
    name: String,
}

async fn pair(State(server): State<Shared>, headers: HeaderMap, bytes: Bytes) -> ApiResult {
    check_version(&headers)?;
    let req: PairRequest = body("pair", &bytes)?;
    server
        .with_db(move |conn| {
            let paired = pairing::pair(conn, &req.code, &req.name)?;
            to_json(json!({
                "device_id": paired.device_id,
                "token": paired.token,
                "epoch": changes::epoch(conn)?,
            }))
        })
        .await
}

#[derive(Deserialize)]
struct Since {
    since: Option<i64>,
}

async fn changes_since(
    State(server): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<Since>,
) -> ApiResult {
    authed(&server, &headers, move |conn, device| {
        let page = changes::since(conn, q.since.unwrap_or(0), PAGE_LIMIT)?;
        // The PC sends its queue before it downloads, so a finished download means it is up to date.
        if !page.more {
            pairing::mark_synced(conn, device)?;
        }
        to_json(page)
    })
    .await
}

async fn devices(State(server): State<Shared>, headers: HeaderMap) -> ApiResult {
    authed(&server, &headers, |conn, device| {
        let list: Vec<Value> = pairing::devices(conn)?
            .into_iter()
            .map(|d| {
                json!({
                    "id": d.id,
                    "name": d.name,
                    "paired_at": d.paired_at,
                    "last_sync_at": d.last_sync_at,
                    "this_pc": d.id == device,
                })
            })
            .collect();
        to_json(list)
    })
    .await
}

async fn send_sale(State(server): State<Shared>, headers: HeaderMap, bytes: Bytes) -> ApiResult {
    // Version and token first: an older PC must hear "Actualizar la app", never "Datos inválidos".
    // A sale the server can't save is a "venta con problema" (422): sending it again won't help, so the PC
    // sets it aside and goes on with its queue (sales rule 27).
    let problem = |e: ApiError| match e.status {
        StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND => ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            ..e
        },
        _ => e,
    };
    authed(&server, &headers, move |conn, _| {
        let sale: sales::SentSale = body("send_sale", &bytes).map_err(problem)?;
        to_json(sales::record_sent(conn, sale).map_err(|e| problem(e.into()))?)
    })
    .await
}

async fn command(
    State(server): State<Shared>,
    Path(name): Path<String>,
    headers: HeaderMap,
    bytes: Bytes,
) -> ApiResult {
    let request_id = headers
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty() && v.len() <= 64);
    authed(&server, &headers, move |conn, _| {
        let args: Value = body(&name, &bytes)?;
        // In online mode every sale goes through the PC's queue and `send_sale`, with the PC's prices.
        if name == "create_sale" {
            return Err(ApiError::from(Error::Invalid(
                "En modo En línea las ventas se mandan con send_sale".into(),
            )));
        }
        let Some(id) = request_id else {
            return Ok(axum::Json(handle::handle(conn, &name, args)?));
        };
        // Sent again after a lost answer: the same answer, and the change isn't made twice.
        let saved: Option<String> = conn
            .query_row(
                "SELECT response FROM server_requests WHERE id = ?1",
                [&id],
                |r| r.get(0),
            )
            .optional()
            .map_err(Error::from)?;
        match saved.as_deref() {
            // Made, but its answer couldn't be kept: say so rather than make it again.
            Some("") => {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "El cambio ya se hizo, pero se perdió la respuesta. Revisarlo antes de hacerlo de nuevo.",
                ));
            }
            Some(saved) => {
                let value = serde_json::from_str(saved).map_err(|_| ApiError::internal())?;
                return Ok(axum::Json(value));
            }
            None => {}
        }
        // The id is kept before the change (the change commits on its own), so a failure after the change
        // can never make it twice.
        conn.execute(
            "DELETE FROM server_requests WHERE created_at < datetime('now', '-7 days')",
            [],
        )
        .map_err(Error::from)?;
        conn.execute(
            "INSERT INTO server_requests (id, response) VALUES (?1, '')",
            [&id],
        )
        .map_err(Error::from)?;
        let value = match handle::handle(conn, &name, args) {
            Ok(value) => value,
            Err(e) => {
                // Not made: the same id may try again.
                let _ = conn.execute("DELETE FROM server_requests WHERE id = ?1", [&id]);
                return Err(e.into());
            }
        };
        conn.execute(
            "UPDATE server_requests SET response = ?2 WHERE id = ?1",
            rusqlite::params![id, value.to_string()],
        )
        .map_err(Error::from)?;
        Ok(axum::Json(value))
    })
    .await
}
