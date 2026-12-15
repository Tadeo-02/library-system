//! Adds made-up merch (cups, T-shirts, toys...) to a database, to try the Merch section.
//! Not part of the app.
//!
//!     npm run seed:merch                      # the app's own database
//!     npm run seed:merch -- --db /tmp/test.db # another one
//!
//! Running it again skips what is already there. Close the app first.

use std::path::PathBuf;

use library_system_lib::db::{
    self,
    products::{self, Fields, Kind, NewProduct},
    tags,
};

type AnyError = Box<dyn std::error::Error>;

/// Title, variant, category, brand, character, price in pesos, stock.
type Item = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    i64,
    i64,
);

const ITEMS: &[Item] = &[
    (
        "Taza Batman logo",
        "Negra 350 ml",
        "Taza",
        "DC",
        "Batman",
        9_000,
        6,
    ),
    (
        "Taza Spider-Man",
        "Blanca 350 ml",
        "Taza",
        "Marvel",
        "Spider-Man",
        9_000,
        4,
    ),
    ("Taza Goku", "Blanca 350 ml", "Taza", "", "Goku", 8_500, 3),
    (
        "Taza Mafalda",
        "Blanca 350 ml",
        "Taza",
        "",
        "Mafalda",
        8_000,
        5,
    ),
    (
        "Remera Superman clásica",
        "S",
        "Remera",
        "DC",
        "Superman",
        18_000,
        2,
    ),
    (
        "Remera Superman clásica",
        "M",
        "Remera",
        "DC",
        "Superman",
        18_000,
        4,
    ),
    (
        "Remera Superman clásica",
        "L",
        "Remera",
        "DC",
        "Superman",
        18_000,
        3,
    ),
    (
        "Remera Superman clásica",
        "XL",
        "Remera",
        "DC",
        "Superman",
        18_000,
        1,
    ),
    (
        "Remera One Piece bandera",
        "M",
        "Remera",
        "",
        "Luffy",
        19_500,
        2,
    ),
    (
        "Remera One Piece bandera",
        "L",
        "Remera",
        "",
        "Luffy",
        19_500,
        2,
    ),
    (
        "Funko Pop Wolverine",
        "",
        "Figura",
        "Marvel",
        "Wolverine",
        32_000,
        2,
    ),
    ("Funko Pop Naruto", "", "Figura", "", "Naruto", 32_000, 1),
    (
        "Figura articulada Batman 18 cm",
        "",
        "Figura",
        "DC",
        "Batman",
        45_000,
        1,
    ),
    (
        "Peluche Pikachu 25 cm",
        "",
        "Juguete",
        "",
        "Pikachu",
        22_000,
        3,
    ),
    (
        "Cubo rompecabezas Avengers",
        "",
        "Juguete",
        "Marvel",
        "",
        12_500,
        4,
    ),
    ("Póster Akira 60 x 90", "", "Póster", "", "", 7_000, 5),
    ("Póster Watchmen 60 x 90", "", "Póster", "DC", "", 7_000, 3),
    (
        "Llavero Escudo Capitán América",
        "",
        "Otro",
        "Marvel",
        "Capitán América",
        4_500,
        10,
    ),
    ("Bolsa de tela Library", "", "Otro", "", "", 6_000, 8),
];

fn app_database() -> Result<PathBuf, AnyError> {
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var("HOME")?).join("Library/Application Support")
    } else {
        match std::env::var("XDG_DATA_HOME") {
            Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
            _ => PathBuf::from(std::env::var("HOME")?).join(".local/share"),
        }
    };
    Ok(dir.join("com.tadeo.librarysystem").join("library.db"))
}

fn main() -> Result<(), AnyError> {
    let mut db_path = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--db" => db_path = Some(PathBuf::from(args.next().ok_or("--db needs a path")?)),
            other => return Err(format!("unknown option {other}").into()),
        }
    }
    let db_path = match db_path {
        Some(path) => path,
        None => app_database()?,
    };
    if let Some(dir) = db_path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let conn = db::open(&db_path)?;
    let tx = conn.unchecked_transaction()?;
    let (mut added, mut skipped) = (0, 0);
    for &(title, variant, category, brand, character, pesos, stock) in ITEMS {
        let known: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM products
                             WHERE kind = 'other' AND title = ?1 AND IFNULL(variant, '') = ?2)",
            [title, variant],
            |r| r.get(0),
        )?;
        if known {
            skipped += 1;
            continue;
        }
        let mut tag_ids = vec![tags::ensure(&tx, "category", category)?];
        if !brand.is_empty() {
            tag_ids.push(tags::ensure(&tx, "brand", brand)?);
        }
        if !character.is_empty() {
            tag_ids.push(tags::ensure(&tx, "character", character)?);
        }
        products::insert(
            &tx,
            &NewProduct {
                fields: Fields {
                    kind: Kind::Other,
                    title: title.into(),
                    variant: (!variant.is_empty()).then(|| variant.into()),
                    price_cents: pesos * 100,
                    tag_ids,
                    ..Fields::default()
                },
                initial_stock: stock,
            },
        )?;
        added += 1;
    }
    tx.commit()?;
    println!(
        "{}: added {added} merch items, {skipped} were already there",
        db_path.display()
    );
    Ok(())
}
