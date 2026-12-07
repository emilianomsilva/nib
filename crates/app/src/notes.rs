use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: i64,
    pub item_id: i64,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NoteInput {
    pub item_id: i64,
    pub content: String,
}

fn map_note_row(row: &Row) -> Result<Note, rusqlite::Error> {
    Ok(Note {
        id: row.get(0)?,
        item_id: row.get(1)?,
        content: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

pub fn create_note(conn: &mut Connection, input: NoteInput) -> Result<Note, AppError> {
    if input.item_id <= 0 {
        return Err(AppError::InvalidInput(
            "item_id must be positive".to_string(),
        ));
    }

    conn.execute(
        "INSERT INTO notes (item_id, content) VALUES (?, ?);",
        params![input.item_id, input.content],
    )?;

    let id = conn.last_insert_rowid();
    get_note(conn, id)?.ok_or_else(|| AppError::NotFound(format!("note {id}")))
}

pub fn get_note(conn: &Connection, id: i64) -> Result<Option<Note>, AppError> {
    let note = conn
        .query_row(
            "SELECT id, item_id, content, created_at, updated_at FROM notes WHERE id = ?",
            params![id],
            map_note_row,
        )
        .optional()?;
    Ok(note)
}

pub fn list_notes_for_item(conn: &Connection, item_id: i64) -> Result<Vec<Note>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, item_id, content, created_at, updated_at FROM notes WHERE item_id = ? ORDER BY id ASC",
    )?;
    let rows = stmt.query_map(params![item_id], map_note_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn update_note(conn: &mut Connection, id: i64, content: &str) -> Result<Note, AppError> {
    let rows = conn.execute(
        "UPDATE notes SET content = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        params![content, id],
    )?;

    if rows == 0 {
        return Err(AppError::NotFound(format!("note {id}")));
    }

    get_note(conn, id)?.ok_or_else(|| AppError::NotFound(format!("note {id}")))
}

pub fn delete_note(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    let rows = conn.execute("DELETE FROM notes WHERE id = ?", params![id])?;
    Ok(rows > 0)
}
