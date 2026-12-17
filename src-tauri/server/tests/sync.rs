//! A real server on 127.0.0.1, with a database in memory, and two PCs talking to it over HTTP.

use std::sync::Arc;

use reqwest::StatusCode;
use rusqlite::Connection;
use serde_json::{Value, json};

use library_server::{Server, Shared, VERSION, VERSION_HEADER, pairing, router, setup};

struct TestServer {
    url: String,
    server: Shared,
    http: reqwest::Client,
}

/// A paired PC.
struct Pc<'a> {
    srv: &'a TestServer,
    token: String,
}

async fn start(conn: Connection) -> TestServer {
    setup(&conn).unwrap();
    let server = Server::new(conn);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = router(Arc::clone(&server));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    TestServer {
        url,
        server,
        http: reqwest::Client::new(),
    }
}

async fn empty_server() -> TestServer {
    start(library_db::open_in_memory().unwrap()).await
}

impl TestServer {
    async fn db<T: Send + 'static>(&self, f: impl FnOnce(&Connection) -> T + Send + 'static) -> T {
        self.server.with_db(move |c| Ok(f(c))).await.unwrap()
    }

    async fn code(&self) -> String {
        self.db(|c| pairing::new_code(c).unwrap()).await
    }

    async fn pair_raw(&self, code: &str, name: &str) -> (StatusCode, Value) {
        let r = self
            .http
            .post(format!("{}/api/pair", self.url))
            .header(VERSION_HEADER, VERSION)
            .json(&json!({ "code": code, "name": name }))
            .send()
            .await
            .unwrap();
        (r.status(), r.json().await.unwrap())
    }

    async fn pc(&self, name: &str) -> Pc<'_> {
        let code = self.code().await;
        let (status, body) = self.pair_raw(&code, name).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        Pc {
            srv: self,
            token: body["token"].as_str().unwrap().to_string(),
        }
    }
}

impl Pc<'_> {
    async fn send(&self, req: reqwest::RequestBuilder) -> (StatusCode, Value) {
        let r = req
            .header(VERSION_HEADER, VERSION)
            .bearer_auth(&self.token)
            .send()
            .await
            .unwrap();
        (r.status(), r.json().await.unwrap())
    }

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        let url = format!("{}/api/{path}", self.srv.url);
        self.send(self.srv.http.post(url).json(&body)).await
    }

    /// A command that must work.
    async fn ok(&self, path: &str, body: Value) -> Value {
        let (status, v) = self.post(path, body).await;
        assert_eq!(status, StatusCode::OK, "{path}: {v}");
        v
    }

    async fn changes(&self, since: i64) -> Value {
        let url = format!("{}/api/changes?since={since}", self.srv.url);
        let (status, v) = self.send(self.srv.http.get(url)).await;
        assert_eq!(status, StatusCode::OK, "{v}");
        v
    }

    async fn new_product(&self, title: &str, price: i64, stock: i64) -> i64 {
        let p = self
            .ok(
                "create_product",
                json!({ "product": {
                    "kind": "comic", "isbn": null, "barcode": null, "title": title,
                    "contributors": [], "publisher": null, "series": null, "issue_number": null,
                    "volume": null, "series_total": null, "edition": null, "variant": null,
                    "format": null, "pages": null, "release_date": null, "is_preorder": false,
                    "price_cents": price, "tag_ids": [], "initial_stock": stock
                }}),
            )
            .await;
        p["id"].as_i64().unwrap()
    }

    async fn stock(&self, id: i64) -> i64 {
        self.ok("product_detail", json!({ "id": id })).await["stock_qty"]
            .as_i64()
            .unwrap()
    }
}

const A1: &str = "7f1c2e0a-0d3b-4b8e-9a51-2f6c1d9e4b10";
const B1: &str = "0b6a1f3e-52c4-4d7a-8e90-c13f5a2d7e64";

/// The server's clock, as the PC would read its own if it were right.
fn now() -> String {
    Connection::open_in_memory()
        .unwrap()
        .query_row("SELECT datetime('now')", [], |r| r.get(0))
        .unwrap()
}

fn sale(request_id: &str, sold_at: &str, product: i64, qty: i64, price: i64) -> Value {
    json!({
        "request_id": request_id,
        "sold_at": sold_at,
        "sent_at": now(),
        "items": [{ "product_id": product, "title": "Saga 1", "qty": qty, "unit_price_cents": price }],
        "payment_method": "cash",
    })
}

/// Rows of one table in a page of changes.
fn rows<'a>(page: &'a Value, table: &str) -> Vec<&'a Value> {
    page["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["table"] == table)
        .collect()
}

#[tokio::test]
async fn two_pcs_sell_offline_and_the_server_fixes_the_count() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let b = srv.pc("Depósito").await;
    let id = a.new_product("Saga 1", 1500, 1).await;

    // B downloads it.
    let page = b.changes(0).await;
    let products = rows(&page, "products");
    assert_eq!(products.len(), 1);
    assert_eq!(products[0]["row"]["title"], "Saga 1");
    assert_eq!(products[0]["row"]["stock_qty"], 1);
    let seen = page["next"].as_i64().unwrap();

    // Both sold the last copy without a connection; A's sale reaches the server first.
    let sa = a
        .ok("send_sale", sale(A1, "2026-12-10 18:00:00", id, 1, 1500))
        .await;
    let sb = b
        .ok("send_sale", sale(B1, "2026-12-10 18:05:00", id, 1, 1400))
        .await;
    assert_eq!(a.stock(id).await, 0);
    assert_eq!(sb["items"][0]["unit_price_cents"], 1400); // B's own price (sales rule 16)
    assert_eq!(sb["sold_at"], "2026-12-10 18:05:00");

    // B's sale was short: an automatic adjustment came first.
    let moves = a.ok("stock_movements", json!({ "product_id": id })).await;
    let auto: Vec<_> = moves
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["reason"] == "auto_adjustment")
        .collect();
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0]["qty_delta"], 1);
    assert_eq!(auto[0]["sale_id"], sb["id"]);

    // Sent again after a lost answer: the same sale, saved once.
    let again = b
        .ok("send_sale", sale(B1, "2026-12-10 18:05:00", id, 1, 1400))
        .await;
    assert_eq!(again["id"], sb["id"]);
    assert_eq!(a.stock(id).await, 0);

    // B downloads only what changed since: both sales, their lines and movements, and the product once.
    let page = b.changes(seen).await;
    assert_eq!(rows(&page, "sales").len(), 2);
    assert_eq!(rows(&page, "sale_items").len(), 2);
    assert_eq!(rows(&page, "stock_movements").len(), 3);
    let products = rows(&page, "products");
    assert_eq!(products.len(), 1);
    assert_eq!(products[0]["row"]["stock_qty"], 0);
    assert!(page["changes"][0]["seq"].as_i64().unwrap() > seen);
    assert_eq!(page["more"], false);
    let next = page["next"].as_i64().unwrap();
    assert!(
        b.changes(next).await["changes"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Voiding A's sale gives back its copy.
    a.ok("void_sale", json!({ "id": sa["id"] })).await;
    assert_eq!(a.stock(id).await, 1);
}

#[tokio::test]
async fn sales_only_go_through_the_queue() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let id = a.new_product("Saga 1", 1500, 3).await;
    let (status, v) = a
        .post(
            "create_sale",
            json!({ "sale": { "items": [{ "product_id": id, "qty": 1 }], "payment_method": "cash" } }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(v["error"].as_str().unwrap().contains("send_sale"));
    assert_eq!(a.stock(id).await, 3);
}

#[tokio::test]
async fn the_rules_errors_come_back_as_they_are() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let id = a.new_product("Saga 1", 1500, 1).await;
    let (status, v) = a
        .post(
            "adjust_stock",
            json!({ "product_id": id, "delta": -2, "reason": "loss", "note": null }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(v["error"], "Solo hay 1 en stock, no se pueden sacar 2");
    let (status, _) = a.post("product_detail", json!({ "id": 999 })).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, v) = a.post("drop_everything", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(v["error"], "Comando desconocido: drop_everything");
}

#[tokio::test]
async fn refuses_a_wrong_token_and_another_version() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let url = format!("{}/api/app_info", srv.url);

    for token in [None, Some("x"), Some("")] {
        let mut req = srv.http.post(&url).header(VERSION_HEADER, VERSION);
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        let r = req.send().await.unwrap();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let v: Value = r.json().await.unwrap();
        assert!(v["error"].as_str().unwrap().contains("emparejada"));
    }

    for version in [None, Some("0.0.1")] {
        let mut req = srv.http.post(&url).bearer_auth(&a.token);
        if let Some(v) = version {
            req = req.header(VERSION_HEADER, v);
        }
        let r = req.send().await.unwrap();
        assert_eq!(r.status(), StatusCode::UPGRADE_REQUIRED);
        let v: Value = r.json().await.unwrap();
        assert!(v["error"].as_str().unwrap().contains("Actualizar la app"));
    }

    // An older PC whose data no longer fits still hears "update", so its queue waits.
    let r = srv
        .http
        .post(format!("{}/api/send_sale", srv.url))
        .header(VERSION_HEADER, "0.0.1")
        .bearer_auth(&a.token)
        .json(&json!({ "old": "shape" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::UPGRADE_REQUIRED);

    // A PC taken away can't come back with its old token.
    srv.db(|c| pairing::unpair(c, 1).unwrap()).await;
    let (status, _) = a.post("app_info", json!({})).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_code_works_once_and_guessing_kills_every_code() {
    let srv = empty_server().await;
    let code = srv.code().await;
    // Typed in lower case and without the dash still works.
    let typed = code.replace('-', "").to_lowercase();
    assert_eq!(srv.pair_raw(&typed, "Mostrador").await.0, StatusCode::OK);
    let (status, v) = srv.pair_raw(&code, "Otra").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(v["error"], pairing::WRONG_CODE);

    // A blank name is refused and doesn't use the code up.
    let code = srv.code().await;
    assert_eq!(srv.pair_raw(&code, "  ").await.0, StatusCode::BAD_REQUEST);

    for _ in 1..pairing::MAX_WRONG_CODES {
        let (_, v) = srv.pair_raw("AAAA-AAAA", "x").await;
        assert_eq!(v["error"], pairing::WRONG_CODE);
    }
    let (_, v) = srv.pair_raw("AAAA-AAAA", "x").await;
    assert_eq!(v["error"], pairing::TOO_MANY_TRIES);
    // The good code died too.
    assert_eq!(
        srv.pair_raw(&code, "Depósito").await.0,
        StatusCode::BAD_REQUEST
    );
    // A new code works again.
    let code = srv.code().await;
    assert_eq!(srv.pair_raw(&code, "Depósito").await.0, StatusCode::OK);
}

#[tokio::test]
async fn an_old_code_is_refused() {
    let srv = empty_server().await;
    let code = srv.code().await;
    srv.db(|c| {
        c.execute(
            "UPDATE server_pairing_codes SET expires_at = datetime('now', '-1 minute')",
            [],
        )
        .unwrap()
    })
    .await;
    assert_eq!(
        srv.pair_raw(&code, "Mostrador").await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn devices_show_when_each_pc_last_synced() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let _b = srv.pc("Depósito").await;
    a.changes(0).await;
    let url = format!("{}/api/devices", srv.url);
    let (status, list) = a.send(srv.http.get(url)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list[0]["name"], "Mostrador");
    assert_eq!(list[0]["this_pc"], true);
    assert!(list[0]["last_sync_at"].is_string());
    assert_eq!(list[1]["this_pc"], false);
    assert!(list[1]["last_sync_at"].is_null());
}

#[tokio::test]
async fn data_from_local_mode_starts_whole_on_the_server() {
    // The PC with the shop's real data becomes the server's (plan: "Pasar de Local a En línea").
    let conn = library_db::open_in_memory().unwrap();
    for title in ["Saga 1", "Saga 2", "Saga 3"] {
        library_db::handle::handle(
            &conn,
            "create_product",
            json!({ "product": {
                "kind": "comic", "isbn": null, "barcode": null, "title": title,
                "contributors": [], "publisher": null, "series": null, "issue_number": null,
                "volume": null, "series_total": null, "edition": null, "variant": null,
                "format": null, "pages": null, "release_date": null, "is_preorder": false,
                "price_cents": 100, "tag_ids": [], "initial_stock": 2
            }}),
        )
        .unwrap();
    }
    let srv = start(conn).await;
    let b = srv.pc("Depósito").await;
    let page = b.changes(0).await;
    assert_eq!(rows(&page, "products").len(), 3);
    assert_eq!(rows(&page, "stock_movements").len(), 3);
    assert!(!rows(&page, "tag_groups").is_empty());
    // The server's own tables never travel, nor does app_state.
    assert!(page["changes"].as_array().unwrap().iter().all(|c| {
        let t = c["table"].as_str().unwrap();
        !t.starts_with("server_") && t != "app_state"
    }));
    // Setting up again on the next start logs nothing new.
    let next = page["next"].as_i64().unwrap();
    srv.db(|c| setup(c).unwrap()).await;
    assert!(
        b.changes(next).await["changes"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(page["epoch"].as_str().unwrap().len() == 32);
}

#[tokio::test]
async fn removed_tags_come_as_an_empty_list_and_pages_split() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let tag = a
        .ok("create_tag", json!({ "group": "genre", "name": "Terror" }))
        .await;
    let id = a.new_product("Saga 1", 100, 1).await;
    let fields = |tags: Vec<i64>| {
        json!({ "id": id, "product": {
            "kind": "comic", "isbn": null, "barcode": null, "title": "Saga 1",
            "contributors": [], "publisher": null, "series": null, "issue_number": null,
            "volume": null, "series_total": null, "edition": null, "variant": null,
            "format": null, "pages": null, "release_date": null, "is_preorder": false,
            "price_cents": 100, "tag_ids": tags
        }})
    };
    let (status, v) = a
        .post("update_product", fields(vec![tag.as_i64().unwrap()]))
        .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let seen = a.changes(0).await["next"].as_i64().unwrap();
    a.ok("update_product", fields(vec![])).await;
    let page = a.changes(seen).await;
    let links = rows(&page, "product_tags");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["key"], id);
    assert_eq!(links[0]["rows"], json!([]));

    // Pages: ask in small steps and get every change once.
    let all = a.changes(0).await["changes"].as_array().unwrap().len();
    let mut since = 0;
    let mut got = 0;
    loop {
        let page = srv
            .db(move |c| {
                serde_json::to_value(library_server::changes::since(c, since, 3).unwrap()).unwrap()
            })
            .await;
        got += page["changes"].as_array().unwrap().len();
        since = page["next"].as_i64().unwrap();
        if page["more"] == false {
            break;
        }
    }
    assert_eq!(got, all);
}

#[tokio::test]
async fn a_sale_the_server_cant_save_is_a_problem_not_an_error_to_retry() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    // A product the server doesn't have: a server rebuilt from an older copy.
    let (status, v) = a
        .post("send_sale", sale(A1, "2026-12-10 18:00:00", 999, 1, 100))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        v["error"]
            .as_str()
            .unwrap()
            .contains("no está en el catálogo")
    );
    let (status, v) = a.post("send_sale", json!({ "request_id": 5 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["error"].as_str().unwrap().starts_with("Datos inválidos"));
}

/// Download what changed into a PC's copy, as the app does: everything if it never synced or the server
/// is another one.
async fn pull(pc: &Pc<'_>, copy: &Connection) {
    use library_db::mirror::{self, Page};
    let state = mirror::state(copy).unwrap();
    let mut since = state.as_ref().map_or(0, |s| s.1);
    let mut pages: Vec<Page> = Vec::new();
    loop {
        let page: Page = serde_json::from_value(pc.changes(since).await).unwrap();
        since = page.next;
        let more = page.more;
        pages.push(page);
        if !more {
            break;
        }
    }
    let same_server = state
        .as_ref()
        .is_some_and(|(epoch, _)| *epoch == pages[0].epoch);
    if state.is_some() && !same_server {
        // Another server: start again from 0.
        mirror::reset(copy).unwrap();
        return Box::pin(pull(pc, copy)).await;
    }
    let full = state.is_none();
    mirror::apply(copy, &pages, full).unwrap();
}

/// Every synced table, row by row, as text.
fn dump(conn: &Connection) -> Vec<String> {
    let mut out = Vec::new();
    for t in library_db::mirror::synced_tables(conn).unwrap() {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT * FROM {}",
                library_db::mirror::quote(&t.name)
            ))
            .unwrap();
        let n = stmt.column_count();
        let mut rows: Vec<String> = stmt
            .query_map([], |r| {
                let cells: Vec<String> = (0..n)
                    .map(|i| format!("{:?}", r.get_ref(i).unwrap()))
                    .collect();
                Ok(format!("{} {}", t.name, cells.join("|")))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        rows.sort();
        out.extend(rows);
    }
    out
}

#[tokio::test]
async fn a_pcs_copy_ends_up_the_same_as_the_server() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let b = srv.pc("Depósito").await;
    let copy = library_db::open_in_memory().unwrap();
    // Local data the PC had before is replaced by the server's.
    library_db::handle::handle(
        &copy,
        "create_tag",
        json!({ "group": "genre", "name": "Solo en esta PC" }),
    )
    .unwrap();
    pull(&b, &copy).await;
    assert_eq!(dump(&copy), srv.db(dump).await);

    // Writes that fire triggers on the server: stock from movements, price history.
    let tag = a
        .ok("create_tag", json!({ "group": "genre", "name": "Terror" }))
        .await;
    let id = a.new_product("Saga 1", 1500, 2).await;
    a.ok(
        "update_product",
        json!({ "id": id, "product": {
            "kind": "comic", "isbn": null, "barcode": null, "title": "Saga 1",
            "contributors": [{ "name": "Brian K. Vaughan", "role": "writer" }],
            "publisher": "Image", "series": null, "issue_number": null,
            "volume": null, "series_total": null, "edition": null, "variant": null,
            "format": null, "pages": null, "release_date": null, "is_preorder": false,
            "price_cents": 1500, "tag_ids": [tag]
        }}),
    )
    .await;
    a.ok(
        "apply_price_change",
        json!({ "change": { "product_ids": [id], "mode": "percent", "value": 1000, "note": null } }),
    )
    .await;
    a.ok(
        "adjust_stock",
        json!({ "product_id": id, "delta": 3, "reason": "purchase", "note": null, "cost_cents": 1000 }),
    )
    .await;
    let s = a
        .ok("send_sale", sale(A1, "2026-12-10 18:00:00", id, 9, 1650))
        .await;
    a.ok("void_sale", json!({ "id": s["id"] })).await;

    pull(&b, &copy).await;
    assert_eq!(dump(&copy), srv.db(dump).await);
    // The triggers were put back: the copy still works as a database of its own.
    assert_eq!(
        library_db::products::get(&copy, id).unwrap().stock_qty,
        srv.db(move |c| library_db::products::get(c, id).unwrap().stock_qty)
            .await
    );
    let triggers: i64 = copy
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'trigger'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(triggers, 2);

    // Tags taken off a product leave the copy too.
    a.ok(
        "update_product",
        json!({ "id": id, "product": {
            "kind": "comic", "isbn": null, "barcode": null, "title": "Saga 1",
            "contributors": [], "publisher": "Image", "series": null, "issue_number": null,
            "volume": null, "series_total": null, "edition": null, "variant": null,
            "format": null, "pages": null, "release_date": null, "is_preorder": false,
            "price_cents": 1650, "tag_ids": []
        }}),
    )
    .await;
    pull(&b, &copy).await;
    assert_eq!(dump(&copy), srv.db(dump).await);
}

#[tokio::test]
async fn another_server_means_downloading_everything_again() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    a.new_product("Saga 1", 1500, 2).await;
    let copy = library_db::open_in_memory().unwrap();
    pull(&a, &copy).await;
    // A server rebuilt from a copy: same data, a new epoch, change numbers from the start.
    srv.db(|c| {
        // The change log and the epoch go, as on a server rebuilt from a PC's copy. The paired PCs stay,
        // so the test can go on.
        let server_things: Vec<(String, String)> = c
            .prepare(
                "SELECT type, name FROM sqlite_schema
                  WHERE name IN ('server_changes', 'server_state')
                     OR (type = 'trigger' AND name LIKE 'server\\_%' ESCAPE '\\')",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for (kind, name) in server_things {
            c.execute_batch(&format!("DROP {kind} IF EXISTS \"{name}\""))
                .unwrap();
        }
        setup(c).unwrap();
    })
    .await;
    a.new_product("Saga 2", 1500, 2).await;
    pull(&a, &copy).await;
    assert_eq!(dump(&copy), srv.db(dump).await);
}

#[tokio::test]
async fn a_change_sent_again_with_the_same_id_is_made_once() {
    let srv = empty_server().await;
    let a = srv.pc("Mostrador").await;
    let id = a.new_product("Saga 1", 1500, 1).await;
    let url = format!("{}/api/adjust_stock", srv.url);
    let body = json!({ "product_id": id, "delta": 2, "reason": "purchase", "note": null, "cost_cents": 1000 });
    for _ in 0..2 {
        let (status, v) = a
            .send(
                srv.http
                    .post(&url)
                    .header(library_server::REQUEST_ID_HEADER, A1)
                    .json(&body),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{v}");
        assert_eq!(v["stock_qty"], 3);
    }
    assert_eq!(a.stock(id).await, 3);
    // A change a rule refused wasn't made: the same id may go again and be made then.
    let bad = json!({ "product_id": id, "delta": -9, "reason": "loss", "note": null });
    let good = json!({ "product_id": id, "delta": -1, "reason": "loss", "note": null });
    for (body, status) in [(bad, StatusCode::BAD_REQUEST), (good, StatusCode::OK)] {
        let (got, v) = a
            .send(
                srv.http
                    .post(&url)
                    .header(library_server::REQUEST_ID_HEADER, B1)
                    .json(&body),
            )
            .await;
        assert_eq!(got, status, "{v}");
    }
    assert_eq!(a.stock(id).await, 2);
}
