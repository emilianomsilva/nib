use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub parent_id: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CollectionInput {
    pub name: String,
    pub description: Option<String>,
    pub parent_id: Option<i64>,
}

fn map_collection_row(row: &Row) -> Result<Collection, rusqlite::Error> {
    Ok(Collection {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        parent_id: row.get(3)?,
        created_at: row.get(4)?,
    })
}

pub fn create_collection(
    conn: &mut Connection,
    input: CollectionInput,
) -> Result<Collection, AppError> {
    let name_trimmed = input.name.trim();
    if name_trimmed.is_empty() {
        return Err(AppError::InvalidInput(
            "collection name cannot be empty".to_string(),
        ));
    }

    conn.execute(
        "INSERT INTO collections (name, description, parent_id) VALUES (?, ?, ?);",
        params![name_trimmed, input.description, input.parent_id],
    )?;

    let id = conn.last_insert_rowid();
    get_collection(conn, id)?.ok_or_else(|| AppError::NotFound(format!("collection {id}")))
}

pub fn get_collection(conn: &Connection, id: i64) -> Result<Option<Collection>, AppError> {
    let col = conn
        .query_row(
            "SELECT id, name, description, parent_id, created_at FROM collections WHERE id = ?",
            params![id],
            map_collection_row,
        )
        .optional()?;
    Ok(col)
}

pub fn list_collections(conn: &Connection) -> Result<Vec<Collection>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, description, parent_id, created_at FROM collections ORDER BY name ASC, id ASC",
    )?;
    let rows = stmt.query_map([], map_collection_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn delete_collection(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    let rows = conn.execute("DELETE FROM collections WHERE id = ?", params![id])?;
    Ok(rows > 0)
}

pub fn add_item_to_collection(
    conn: &mut Connection,
    item_id: i64,
    collection_id: i64,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT OR IGNORE INTO item_collections (item_id, collection_id) VALUES (?, ?);",
        params![item_id, collection_id],
    )?;
    Ok(())
}

pub fn remove_item_from_collection(
    conn: &mut Connection,
    item_id: i64,
    collection_id: i64,
) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM item_collections WHERE item_id = ? AND collection_id = ?;",
        params![item_id, collection_id],
    )?;
    Ok(())
}

pub fn list_item_collections(conn: &Connection, item_id: i64) -> Result<Vec<Collection>, AppError> {
    let mut stmt = conn.prepare(
        r#"SELECT c.id, c.name, c.description, c.parent_id, c.created_at
           FROM collections c
           JOIN item_collections ic ON ic.collection_id = c.id
           WHERE ic.item_id = ?
           ORDER BY c.name ASC;"#,
    )?;
    let rows = stmt.query_map(params![item_id], map_collection_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn list_item_collection_ids(conn: &Connection, item_id: i64) -> Result<Vec<i64>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT collection_id FROM item_collections WHERE item_id = ? ORDER BY collection_id ASC",
    )?;
    let rows = stmt.query_map(params![item_id], |row| row.get(0))?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}
