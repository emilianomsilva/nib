use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::search::SearchQuery;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSearch {
    pub id: i64,
    pub name: String,
    pub query: SearchQuery,
    pub created_at: String,
    pub updated_at: String,
}

pub fn create_saved_search(
    conn: &mut Connection,
    name: &str,
    query: SearchQuery,
) -> Result<SavedSearch, AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::InvalidInput(
            "saved search name cannot be empty".to_string(),
        ));
    }
    let query_json = serde_json::to_string(&query)?;
    conn.execute(
        "INSERT INTO saved_searches (name, query_json) VALUES (?, ?)",
        params![name, query_json],
    )?;
    get_saved_search(conn, conn.last_insert_rowid())?
        .ok_or_else(|| AppError::NotFound("saved search was not created".to_string()))
}

pub fn get_saved_search(conn: &Connection, id: i64) -> Result<Option<SavedSearch>, AppError> {
    conn.query_row(
        "SELECT id, name, query_json, created_at, updated_at FROM saved_searches WHERE id = ?",
        params![id],
        map_row,
    )
    .optional()
    .map_err(AppError::from)
}

pub fn list_saved_searches(conn: &Connection) -> Result<Vec<SavedSearch>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, query_json, created_at, updated_at FROM saved_searches ORDER BY lower(name), id",
    )?;
    let rows = stmt.query_map([], map_row)?;
    let mut searches = Vec::new();
    for row in rows {
        searches.push(row?);
    }
    Ok(searches)
}

pub fn delete_saved_search(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    Ok(conn.execute("DELETE FROM saved_searches WHERE id = ?", params![id])? > 0)
}

fn map_row(row: &rusqlite::Row<'_>) -> Result<SavedSearch, rusqlite::Error> {
    let query_json: String = row.get(2)?;
    let query = serde_json::from_str(&query_json).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(SavedSearch {
        id: row.get(0)?,
        name: row.get(1)?,
        query,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}
