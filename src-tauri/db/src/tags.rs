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
    /// Only a category can be inactive (catalog rule 23): new products can't take it.
    pub active: bool,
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
        "SELECT t.id, t.name, COUNT(p.id), t.active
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
                    active: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok(groups.into_iter().map(|(_, g)| g).collect())
}

/// The tag of a group with this name, case ignored. Compared in Rust, because SQLite's `NOCASE` ignores case only
/// for ASCII: "Póster" and "PÓSTER" would be two. `except`: a tag to leave out.
fn find(conn: &Connection, group_id: i64, name: &str, except: Option<i64>) -> Result<Option<Tag>> {
    let key = name.to_lowercase();
    let mut stmt = conn.prepare_cached(
        "SELECT id, name, active FROM tags WHERE group_id = ?1 AND id IS NOT ?2 ORDER BY id",
    )?;
    let mut rows = stmt.query(params![group_id, except])?;
    while let Some(r) = rows.next()? {
        let name: String = r.get(1)?;
        if name.to_lowercase() == key {
            return Ok(Some(Tag {
                id: r.get(0)?,
                name,
                products: 0,
                active: r.get(2)?,
            }));
        }
    }
    Ok(None)
}

/// The id of a tag, creating it if needed. Upper and lower case count as the same tag. An inactive category with
/// that name becomes active again (catalog rule 25).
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
    if let Some(tag) = find(conn, group_id, name, None)? {
        if !tag.active {
            conn.execute("UPDATE tags SET active = 1 WHERE id = ?1", [tag.id])?;
        }
        return Ok(tag.id);
    }
    conn.execute(
        "INSERT INTO tags (group_id, name) VALUES (?1, ?2)",
        params![group_id, name],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The group of a merch category. Other tags can't be renamed or made inactive.
fn category_group(conn: &Connection, id: i64) -> Result<i64> {
    conn.query_row(
        "SELECT g.id FROM tags t JOIN tag_groups g ON g.id = t.group_id
          WHERE t.id = ?1 AND g.key = 'category'",
        [id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| {
        Error::Invalid("No se encontró la categoría. Volver a abrir la lista de categorías".into())
    })
}

/// Rename a merch category, on all its products at once (catalog rule 15).
pub fn rename_category(conn: &Connection, id: i64, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("La categoría necesita un nombre".into()));
    }
    let tx = conn.unchecked_transaction()?;
    let group_id = category_group(&tx, id)?;
    if let Some(other) = find(&tx, group_id, name, Some(id))? {
        return Err(Error::Invalid(if other.active {
            format!("Ya hay una categoría \"{}\". Usar otro nombre", other.name)
        } else {
            format!(
                "Ya hay una categoría \"{}\", dada de baja. Activarla o usar otro nombre",
                other.name
            )
        }));
    }
    tx.execute("UPDATE tags SET name = ?1 WHERE id = ?2", params![name, id])?;
    tx.commit()?;
    Ok(())
}

/// Make a merch category inactive, or active again (catalog rule 23). Its products don't change.
pub fn set_category_active(conn: &Connection, id: i64, active: bool) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    category_group(&tx, id)?;
    tx.execute(
        "UPDATE tags SET active = ?1 WHERE id = ?2",
        params![active, id],
    )?;
    tx.commit()?;
    Ok(())
}

/// Catalog rule 24: a product can't take an inactive category, but one it already has stays. `product_id`: the
/// product being edited, `None` for a new one.
pub(crate) fn check_active(
    conn: &Connection,
    product_id: Option<i64>,
    tag_ids: &[i64],
) -> Result<()> {
    let mut stmt = conn.prepare_cached(
        "SELECT name FROM tags t
          WHERE t.id = ?1 AND t.active = 0
            AND NOT EXISTS (SELECT 1 FROM product_tags WHERE product_id = ?2 AND tag_id = t.id)",
    )?;
    for tag_id in tag_ids {
        let name: Option<String> = stmt
            .query_row(params![tag_id, product_id], |r| r.get(0))
            .optional()?;
        if let Some(name) = name {
            return Err(Error::Invalid(format!(
                "La categoría \"{name}\" está dada de baja. Elegir otra o activarla en Categorías"
            )));
        }
    }
    Ok(())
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
    use crate::open_in_memory;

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

    /// (name, active, products) of a category.
    fn category(conn: &Connection, id: i64) -> (String, bool, i64) {
        let groups = list(conn).unwrap();
        let tag = groups[7].tags.iter().find(|t| t.id == id).unwrap();
        (tag.name.clone(), tag.active, tag.products)
    }

    #[test]
    fn renames_a_category_but_not_to_another_ones_name() {
        let conn = open_in_memory().unwrap();
        let cup = ensure(&conn, "category", "Taza").unwrap();
        let poster = ensure(&conn, "category", "Póster").unwrap();
        rename_category(&conn, cup, " Tazas ").unwrap();
        assert_eq!(category(&conn, cup).0, "Tazas");
        rename_category(&conn, cup, "TAZAS").unwrap(); // its own name, other case
        assert_eq!(category(&conn, cup).0, "TAZAS");

        // Case is ignored for accented letters too.
        let error = rename_category(&conn, cup, "PÓSTER").unwrap_err();
        assert_eq!(
            error.to_string(),
            "Ya hay una categoría \"Póster\". Usar otro nombre"
        );
        set_category_active(&conn, poster, false).unwrap();
        let error = rename_category(&conn, cup, "póster").unwrap_err();
        assert!(error.to_string().contains("dada de baja"), "{error}");
        assert!(rename_category(&conn, cup, "  ").is_err());
        assert_eq!(category(&conn, cup).0, "TAZAS");
    }

    #[test]
    fn adding_an_inactive_category_makes_it_active_again() {
        let conn = open_in_memory().unwrap();
        let poster = ensure(&conn, "category", "Póster").unwrap();
        set_category_active(&conn, poster, false).unwrap();
        assert!(!category(&conn, poster).1);
        assert_eq!(ensure(&conn, "category", "PÓSTER").unwrap(), poster);
        assert_eq!(category(&conn, poster), ("Póster".into(), true, 0));
    }

    #[test]
    fn only_categories_can_be_renamed_or_made_inactive() {
        let conn = open_in_memory().unwrap();
        let brand = ensure(&conn, "brand", "DC").unwrap();
        assert!(rename_category(&conn, brand, "Marvel").is_err());
        assert!(set_category_active(&conn, brand, false).is_err());
        assert!(set_category_active(&conn, 9999, false).is_err());
    }

    #[test]
    fn refuses_blank_names_and_unknown_groups() {
        let conn = open_in_memory().unwrap();
        assert!(ensure(&conn, "genre", "  ").is_err());
        assert!(ensure(&conn, "nope", "X").is_err());
    }
}
