//! `library-server`: the server of online mode. See `lib.rs` for what it does.
//!
//! ```text
//! library-server serve     --db <file> [--listen 127.0.0.1:8080]
//! library-server pair-code --db <file>
//! library-server devices   --db <file>
//! library-server unpair    --db <file> <id>
//! ```
//!
//! It speaks plain HTTP. On the internet it must sit behind HTTPS (a reverse proxy): tokens and the shop's
//! data travel in every request.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use library_server::{Server, pairing, router, setup};

const USAGE: &str = "Uso:
  library-server serve     --db <archivo> [--listen 127.0.0.1:8080]
  library-server pair-code --db <archivo>
  library-server devices   --db <archivo>
  library-server unpair    --db <archivo> <id>";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut db = None;
    let mut listen = "127.0.0.1:8080".to_string();
    let mut rest = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--db" => db = Some(PathBuf::from(it.next().ok_or(USAGE)?)),
            "--listen" => listen = it.next().ok_or(USAGE)?,
            _ => rest.push(a),
        }
    }
    let db = db.ok_or(USAGE)?;
    // Only `serve` may start a new database: a mistyped path elsewhere would hand out codes for an empty one.
    if rest.first().map(String::as_str) != Some("serve") && !db.exists() {
        return Err(format!("No existe la base {}", db.display()));
    }
    let conn = library_db::open(&db).map_err(|e| e.to_string())?;
    // `pair-code` may run while the server has the file open.
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    setup(&conn).map_err(|e| e.to_string())?;
    match rest.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["serve"] => serve(conn, &listen),
        ["pair-code"] => {
            let code = pairing::new_code(&conn).map_err(|e| e.to_string())?;
            println!(
                "Código para emparejar una PC: {code}\nVale {} minutos y una sola vez.",
                pairing::CODE_MINUTES
            );
            Ok(())
        }
        ["devices"] => {
            for d in pairing::devices(&conn).map_err(|e| e.to_string())? {
                println!(
                    "{}\t{}\temparejada {}\túltima sincronización {}",
                    d.id,
                    d.name,
                    d.paired_at,
                    d.last_sync_at.as_deref().unwrap_or("nunca")
                );
            }
            Ok(())
        }
        ["unpair", id] => {
            let id = id.parse().map_err(|_| USAGE)?;
            pairing::unpair(&conn, id).map_err(|e| e.to_string())?;
            println!("La PC {id} ya no puede conectarse.");
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn serve(conn: rusqlite::Connection, listen: &str) -> Result<(), String> {
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let listener = tokio::net::TcpListener::bind(listen)
            .await
            .map_err(|e| format!("No se pudo escuchar en {listen}: {e}"))?;
        eprintln!(
            "library-server {} escuchando en {listen}",
            library_server::VERSION
        );
        axum::serve(listener, router(Server::new(conn)))
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
            .map_err(|e| e.to_string())
    })
}
