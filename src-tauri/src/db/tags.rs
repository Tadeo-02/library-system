//! Tags live in fixed groups (type, brand, character...). See `tag_groups`.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Serialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    /// Active products with this tag.
    pub products: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TagGroup {
    pub key: String,
    pub name: String,
    pub tags: Vec<Tag>,
}

/// Every group in display order, each with its tags by name.
pub fn list(conn: &Connection) -> Result<Vec<TagGroup>> {
    let mut groups: Vec<(i64, TagGroup)> = conn
        .prepare("SELECT id, key, name FROM tag_groups ORDER BY id")?
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                TagGroup {
                    key: r.get(1)?,
                    name: r.get(2)?,
                    tags: vec![],
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT t.id, t.name, COUNT(p.id)
           FROM tags t
           LEFT JOIN product_tags pt ON pt.tag_id = t.id
           LEFT JOIN products p ON p.id = pt.product_id AND p.active = 1
          WHERE t.group_id = ?1
          GROUP BY t.id ORDER BY t.name",
    )?;
    for (id, group) in &mut groups {
        group.tags = stmt
            .query_map([*id], |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    products: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok(groups.into_iter().map(|(_, g)| g).collect())
}

/// The id of a tag, creating it if needed. Upper and lower case count as the same tag.
pub fn ensure(conn: &Connection, group: &str, name: &str) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("La etiqueta necesita un nombre".into()));
    }
    let group_id: i64 = conn
        .query_row("SELECT id FROM tag_groups WHERE key = ?1", [group], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or_else(|| Error::Invalid(format!("No existe el grupo de etiquetas \"{group}\"")))?;
    conn.execute(
        "INSERT INTO tags (group_id, name) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
        params![group_id, name],
    )?;
    Ok(conn.query_row(
        "SELECT id FROM tags WHERE group_id = ?1 AND name = ?2",
        params![group_id, name],
        |r| r.get(0),
    )?)
}

/// Replace a product's tags. Run inside a transaction.
pub(crate) fn set(conn: &Connection, product_id: i64, tag_ids: &[i64]) -> Result<()> {
    conn.execute(
        "DELETE FROM product_tags WHERE product_id = ?1",
        [product_id],
    )?;
    let mut stmt = conn.prepare_cached(
        "INSERT INTO product_tags (product_id, tag_id) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
    )?;
    for tag_id in tag_ids {
        stmt.execute([product_id, *tag_id])?;
    }
    Ok(())
}

pub fn for_product(conn: &Connection, product_id: i64) -> Result<Vec<i64>> {
    let mut stmt =
        conn.prepare("SELECT tag_id FROM product_tags WHERE product_id = ?1 ORDER BY tag_id")?;
    let ids = stmt.query_map([product_id], |r| r.get(0))?;
    Ok(ids.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn groups_are_seeded_and_tags_ignore_case() {
        let conn = open_in_memory().unwrap();
        let a = ensure(&conn, "character", "Batman").unwrap();
        assert_eq!(ensure(&conn, "character", " BATMAN ").unwrap(), a);
        // The same name in another group is another tag.
        assert_ne!(ensure(&conn, "line", "Batman").unwrap(), a);
        let groups = list(&conn).unwrap();
        assert_eq!(groups.len(), 8);
        assert_eq!(groups[7].name, "Categoría");
        assert_eq!(groups[7].tags.len(), 6);
        assert_eq!(groups[0].key, "type");
        assert_eq!(groups[4].tags[0].name, "Batman");
    }

    #[test]
    fn refuses_blank_names_and_unknown_groups() {
        let conn = open_in_memory().unwrap();
        assert!(ensure(&conn, "genre", "  ").is_err());
        assert!(ensure(&conn, "nope", "X").is_err());
    }
}
