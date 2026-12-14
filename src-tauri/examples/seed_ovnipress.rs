//! Loads the local Ovnipress sample into a database, for testing. Not part of the app.
//!
//!     npm run seed:ovnipress                      # the app's own database
//!     npm run seed:ovnipress -- --db /tmp/test.db # another one
//!
//! Running it again only adds products that aren't there yet. Close the app first.

use std::collections::BTreeMap;
use std::path::PathBuf;

use library_system_lib::db::{
    self,
    contributors::{Contributor, Role},
    products::{self, Fields, Kind, NewProduct},
    tags,
};
use serde::Deserialize;

type AnyError = Box<dyn std::error::Error>;

#[derive(Deserialize)]
struct Sample {
    title: String,
    series: Option<String>,
    number: Option<String>,
    number_kind: Option<String>,
    series_total: Option<i64>,
    edition: Option<String>,
    variant: Option<String>,
    publisher: Option<String>,
    categories: Vec<String>,
    genre: Option<String>,
    authors: Vec<SampleAuthor>,
    format: Option<String>,
    pages: Option<i64>,
    isbn: Option<String>,
    sku: Option<String>,
    sku_rounded: bool,
    price_cents: Option<i64>,
    in_stock: bool,
    url: String,
}

#[derive(Deserialize)]
struct SampleAuthor {
    name: String,
    role: Option<String>,
}

fn valid_ean13(code: &str) -> bool {
    if code.len() != 13 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let sum: u32 = code
        .bytes()
        .enumerate()
        .map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    sum.is_multiple_of(10)
}

/// Keep a code only if it can be real.
fn usable(code: &Option<String>) -> Option<String> {
    code.clone()
        .filter(|c| valid_ean13(c) && !products::is_rounded_code(c))
}

/// The store mixes type, brand, line and character in one category menu. Split them up.
fn tags_for(s: &Sample) -> Vec<(&'static str, &'static str)> {
    let mut found = Vec::new();
    let path = s.categories.join(" > ").to_lowercase();
    let has = |text: &str| path.contains(text);

    if has("manga") {
        found.push(("type", "Manga"));
    } else if has("infantil") {
        found.push(("type", "Infantil/Juvenil"));
    } else if has("cómics") {
        found.push(("type", "Cómic"));
    }
    if has("nacional") {
        found.push(("origin", "Nacional"));
    }
    for (text, group, name) in [
        ("dc comics", "brand", "DC Comics"),
        ("marvel", "brand", "Marvel"),
        ("star wars", "brand", "Star Wars"),
        ("disney", "brand", "Disney"),
        ("tmnt", "brand", "TMNT"),
        ("motu", "brand", "MOTU"),
        ("black label", "line", "Black Label"),
        ("absolute", "line", "Absolute"),
        ("esenciales dc", "line", "Esenciales DC"),
        ("vértigo", "line", "Vertigo"),
        ("ovni manga", "line", "Ovni Manga"),
        ("planeta manga", "line", "Planeta Manga"),
        ("moztros manga", "line", "Moztros Manga"),
        ("> batman", "character", "Batman"),
        ("> superman", "character", "Superman"),
        ("> flash", "character", "Flash"),
        ("green lantern", "character", "Green Lantern"),
        ("green arrow", "character", "Green Arrow"),
        ("wonder woman", "character", "Wonder Woman"),
        ("nightwing", "character", "Nightwing"),
        ("liga de la justicia", "character", "Liga de la Justicia"),
    ] {
        if has(text) {
            found.push((group, name));
        }
    }
    match s.genre.as_deref().map(str::to_lowercase).as_deref() {
        Some("shônen" | "shounen") => found.push(("genre", "Shonen")),
        Some("shôjo") => found.push(("genre", "Shojo")),
        Some("seinen") => found.push(("genre", "Seinen")),
        Some("yuri") => found.push(("genre", "Yuri")),
        Some("kodomo (kids)") => found.push(("genre", "Kodomo")),
        Some("distrito manhwa") => found.push(("origin", "Manhwa")),
        _ => {}
    }
    found
}

/// The store's real quantities aren't in the sample, only "in stock" or not. Make up 1 to 10,
/// always the same for the same product.
fn made_up_stock(s: &Sample) -> i64 {
    if !s.in_stock {
        return 0;
    }
    let hash = s.url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    i64::try_from(hash % 10).unwrap_or(0) + 1
}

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
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../seed/ovnipress-sample.json");
    let text = std::fs::read_to_string(&file).map_err(|e| {
        format!(
            "can't read {}: {e}. See seed/README.md to create it",
            file.display()
        )
    })?;
    let samples: Vec<Sample> = serde_json::from_str(&text)?;

    if let Some(dir) = db_path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let conn = db::open(&db_path)?;
    let tx = conn.unchecked_transaction()?;
    let (mut added, mut skipped, mut no_code, mut rounded, mut units) = (0, 0, 0, 0, 0);
    let mut tag_counts: BTreeMap<String, usize> = BTreeMap::new();
    for s in &samples {
        let known: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM products WHERE source_url = ?1)",
            [&s.url],
            |r| r.get(0),
        )?;
        if known {
            skipped += 1;
            continue;
        }
        let isbn = usable(&s.isbn);
        let barcode = usable(&s.sku).filter(|c| Some(c) != isbn.as_ref());
        no_code += usize::from(isbn.is_none() && barcode.is_none());
        rounded += usize::from(s.sku_rounded);
        let mut tag_ids = Vec::new();
        for (group, name) in tags_for(s) {
            tag_ids.push(tags::ensure(&tx, group, name)?);
            *tag_counts.entry(format!("{group}: {name}")).or_default() += 1;
        }
        let is_issue = s.number_kind.as_deref() == Some("issue");
        let stock = made_up_stock(s);
        units += stock;
        let id = products::insert(
            &tx,
            &NewProduct {
                fields: Fields {
                    // Prose books sit in the store's uncategorized "Productos".
                    kind: if s.categories.iter().all(|c| c == "Productos") && s.series.is_none() {
                        Kind::Book
                    } else {
                        Kind::Comic
                    },
                    isbn,
                    barcode,
                    title: s.title.clone(),
                    contributors: s
                        .authors
                        .iter()
                        .map(|a| Contributor {
                            name: a.name.clone(),
                            role: match a.role.as_deref() {
                                Some("guion" | "guión") => Role::Writer,
                                Some("arte" | "dibujo") => Role::Artist,
                                Some("color") => Role::Colorist,
                                _ => Role::Author,
                            },
                        })
                        .collect(),
                    publisher: s.publisher.clone(),
                    series: s.series.clone(),
                    issue_number: s.number.clone().filter(|_| is_issue),
                    volume: s.number.clone().filter(|_| !is_issue),
                    series_total: s.series_total,
                    edition: s.edition.clone(),
                    variant: s.variant.clone(),
                    format: s.format.clone(),
                    pages: s.pages,
                    price_cents: s.price_cents.unwrap_or(0),
                    tag_ids,
                    allow_shared_code: true,
                    ..Fields::default()
                },
                initial_stock: stock,
            },
        )
        .map_err(|e| format!("{}: {e}", s.url))?;
        tx.execute(
            "UPDATE products SET source_url = ?2 WHERE id = ?1",
            (id, &s.url),
        )?;
        added += 1;
    }
    tx.commit()?;

    println!("Database: {}", db_path.display());
    println!("Added {added} products ({units} units, made-up stock). Already there: {skipped}.");
    println!("Store codes dropped because a spreadsheet rounded them: {rounded}.");
    println!("Added without any usable code: {no_code}.");
    for (tag, n) in tag_counts {
        println!("  {tag}: {n}");
    }
    Ok(())
}
