use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CitationEdge {
    pub id: i64,
    pub citing_item_id: i64,
    pub cited_item_id: i64,
    pub created_at: String,
}

fn map_citation_row(row: &Row) -> Result<CitationEdge, rusqlite::Error> {
    Ok(CitationEdge {
        id: row.get(0)?,
        citing_item_id: row.get(1)?,
        cited_item_id: row.get(2)?,
        created_at: row.get(3)?,
    })
}

pub fn create_citation_edge(
    conn: &mut Connection,
    citing_id: i64,
    cited_id: i64,
) -> Result<CitationEdge, AppError> {
    if citing_id <= 0 || cited_id <= 0 {
        return Err(AppError::InvalidInput(
            "item IDs must be positive".to_string(),
        ));
    }
    if citing_id == cited_id {
        return Err(AppError::InvalidInput(
            "item cannot cite itself".to_string(),
        ));
    }

    conn.execute(
        "INSERT OR IGNORE INTO citation_edges (citing_item_id, cited_item_id) VALUES (?, ?);",
        params![citing_id, cited_id],
    )?;

    let edge = conn
        .query_row(
            "SELECT id, citing_item_id, cited_item_id, created_at FROM citation_edges WHERE citing_item_id = ? AND cited_item_id = ?",
            params![citing_id, cited_id],
            map_citation_row,
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("citation edge {citing_id}->{cited_id}")))?;

    Ok(edge)
}

pub fn get_citation_edge(conn: &Connection, id: i64) -> Result<Option<CitationEdge>, AppError> {
    let edge = conn
        .query_row(
            "SELECT id, citing_item_id, cited_item_id, created_at FROM citation_edges WHERE id = ?",
            params![id],
            map_citation_row,
        )
        .optional()?;
    Ok(edge)
}

pub fn list_citations_for_item(
    conn: &Connection,
    item_id: i64,
) -> Result<Vec<CitationEdge>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, citing_item_id, cited_item_id, created_at FROM citation_edges WHERE citing_item_id = ? OR cited_item_id = ? ORDER BY id ASC",
    )?;
    let rows = stmt.query_map(params![item_id, item_id], map_citation_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn delete_citation_edge(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    let rows = conn.execute("DELETE FROM citation_edges WHERE id = ?", params![id])?;
    Ok(rows > 0)
}
