use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Annotation {
    pub id: i64,
    pub item_id: i64,
    pub page: Option<i64>,
    pub highlight: Option<String>,
    pub comment: Option<String>,
    pub bbox_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnnotationInput {
    pub item_id: i64,
    pub page: Option<i64>,
    pub highlight: Option<String>,
    pub comment: Option<String>,
    pub bbox_json: Option<String>,
}

fn map_annotation_row(row: &Row) -> Result<Annotation, rusqlite::Error> {
    Ok(Annotation {
        id: row.get(0)?,
        item_id: row.get(1)?,
        page: row.get(2)?,
        highlight: row.get(3)?,
        comment: row.get(4)?,
        bbox_json: row.get(5)?,
        created_at: row.get(6)?,
    })
}

pub fn create_annotation(
    conn: &mut Connection,
    input: AnnotationInput,
) -> Result<Annotation, AppError> {
    if input.item_id <= 0 {
        return Err(AppError::InvalidInput(
            "item_id must be positive".to_string(),
        ));
    }

    conn.execute(
        r#"INSERT INTO annotations (item_id, page, highlight, comment, bbox_json)
           VALUES (?, ?, ?, ?, ?);"#,
        params![
            input.item_id,
            input.page,
            input.highlight,
            input.comment,
            input.bbox_json
        ],
    )?;

    let id = conn.last_insert_rowid();
    get_annotation(conn, id)?.ok_or_else(|| AppError::NotFound(format!("annotation {id}")))
}

pub fn get_annotation(conn: &Connection, id: i64) -> Result<Option<Annotation>, AppError> {
    let ann = conn
        .query_row(
            "SELECT id, item_id, page, highlight, comment, bbox_json, created_at FROM annotations WHERE id = ?",
            params![id],
            map_annotation_row,
        )
        .optional()?;
    Ok(ann)
}

pub fn list_annotations_for_item(
    conn: &Connection,
    item_id: i64,
) -> Result<Vec<Annotation>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, item_id, page, highlight, comment, bbox_json, created_at FROM annotations WHERE item_id = ? ORDER BY page ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![item_id], map_annotation_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn delete_annotation(conn: &mut Connection, id: i64) -> Result<bool, AppError> {
    let rows = conn.execute("DELETE FROM annotations WHERE id = ?", params![id])?;
    Ok(rows > 0)
}
