//! Writers, artists and other people behind a product, each with a role.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// The general role, for when the exact one isn't known.
    #[default]
    Author,
    Writer,
    Artist,
    Colorist,
    Cover,
    Translator,
    Other,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Role::Author => "author",
            Role::Writer => "writer",
            Role::Artist => "artist",
            Role::Colorist => "colorist",
            Role::Cover => "cover",
            Role::Translator => "translator",
            Role::Other => "other",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "writer" => Role::Writer,
            "artist" => Role::Artist,
            "colorist" => Role::Colorist,
            "cover" => Role::Cover,
            "translator" => Role::Translator,
            "other" => Role::Other,
            _ => Role::Author, // the CHECK rule allows nothing else
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contributor {
    pub name: String,
    #[serde(default)]
    pub role: Role,
}

/// Replace a product's contributors, keeping the given order. Blank names are skipped.
/// Returns the display text for `products.authors`. Run inside a transaction.
pub(crate) fn set(
    conn: &Connection,
    product_id: i64,
    people: &[Contributor],
) -> Result<Option<String>> {
    conn.execute(
        "DELETE FROM product_contributors WHERE product_id = ?1",
        [product_id],
    )?;
    let mut names: Vec<&str> = Vec::new();
    for (i, person) in people.iter().enumerate() {
        let name = person.name.trim();
        if name.is_empty() {
            continue;
        }
        conn.prepare_cached("INSERT INTO contributors (name) VALUES (?1) ON CONFLICT DO NOTHING")?
            .execute([name])?;
        conn.prepare_cached(
            "INSERT INTO product_contributors (product_id, contributor_id, role, position)
             SELECT ?1, id, ?3, ?4 FROM contributors WHERE name = ?2
             ON CONFLICT DO NOTHING",
        )?
        .execute(params![product_id, name, person.role.as_str(), i as i64])?;
        // Someone who writes and draws is shown once.
        if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            names.push(name);
        }
    }
    Ok((!names.is_empty()).then(|| names.join("; ")))
}

pub fn for_product(conn: &Connection, product_id: i64) -> Result<Vec<Contributor>> {
    let mut stmt = conn.prepare(
        "SELECT c.name, pc.role FROM product_contributors pc
           JOIN contributors c ON c.id = pc.contributor_id
          WHERE pc.product_id = ?1 ORDER BY pc.position",
    )?;
    let rows = stmt.query_map([product_id], |r| {
        Ok(Contributor {
            name: r.get(0)?,
            role: Role::parse(&r.get::<_, String>(1)?),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
