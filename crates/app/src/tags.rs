use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    pub created_at: String,
}

fn map_tag_row(row: &Row) -> Result<Tag, rusqlite::Error> {
    Ok(Tag {
        id: row.get(0)?,
        name: row.get(1)?,
        created_at: row.get(2)?,
    })
}

pub fn create_tag(conn: &mut Connection, name: &str) -> Result<Tag, AppError> {
    let name_trimmed = name.trim();
    if name_trimmed.is_empty() {
        return Err(AppError::InvalidInput(
            "tag name cannot be empty".to_string(),
        ));
    }

    conn.execute(
        "INSERT OR IGNORE INTO tags (name) VALUES (?);",
        params![name_trimmed],
    )?;

    let tag = conn
        .query_row(
            "SELECT id, name, created_at FROM tags WHERE name = ?",
            params![name_trimmed],
            map_tag_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("tag {name_trimmed}")))?;

    Ok(tag)
}

pub fn list_tags(conn: &Connection) -> Result<Vec<Tag>, AppError> {
    let mut stmt = conn.prepare("SELECT id, name, created_at FROM tags ORDER BY name ASC")?;
    let rows = stmt.query_map([], map_tag_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn delete_tag(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    let rows = conn.execute("DELETE FROM tags WHERE id = ?", params![id])?;
    Ok(rows > 0)
}

pub fn add_tag_to_item(conn: &mut Connection, item_id: i64, tag_id: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT OR IGNORE INTO item_tags (item_id, tag_id) VALUES (?, ?);",
        params![item_id, tag_id],
    )?;
    Ok(())
}

pub fn remove_tag_from_item(
    conn: &mut Connection,
    item_id: i64,
    tag_id: i64,
) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM item_tags WHERE item_id = ? AND tag_id = ?;",
        params![item_id, tag_id],
    )?;
    Ok(())
}

pub fn list_item_tags(conn: &Connection, item_id: i64) -> Result<Vec<Tag>, AppError> {
    let mut stmt = conn.prepare(
        r#"SELECT t.id, t.name, t.created_at
           FROM tags t
           JOIN item_tags it ON it.tag_id = t.id
           WHERE it.item_id = ?
           ORDER BY t.name ASC;"#,
    )?;
    let rows = stmt.query_map(params![item_id], map_tag_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}
