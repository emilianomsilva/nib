use rusqlite::types::Value;
use rusqlite::{Connection, Row};

use crate::error::StorageError;
use crate::models::{
    LibraryItemRecord, LibraryPage, LibraryQuery, LibraryQueryCursor, SortField, SortOrder,
};

pub const LIBRARY_ITEM_SELECT: &str =
    "id, sha256, document_type, title, authors_json, year, doi, isbn, arxiv_id, pmid, pmcid, abstract_text, journal, volume, issue, pages, publisher, url, starred, tags, version, canonical_json, provenance_json, field_locks_json, created_at, updated_at";

pub fn map_library_item_row(row: &Row) -> Result<LibraryItemRecord, rusqlite::Error> {
    Ok(LibraryItemRecord {
        id: row.get(0)?,
        sha256: row.get(1)?,
        document_type: row.get(2)?,
        title: row.get(3)?,
        authors_json: row.get(4)?,
        year: row.get(5)?,
        doi: row.get(6)?,
        isbn: row.get(7)?,
        arxiv_id: row.get(8)?,
        pmid: row.get(9)?,
        pmcid: row.get(10)?,
        abstract_text: row.get(11)?,
        journal: row.get(12)?,
        volume: row.get(13)?,
        issue: row.get(14)?,
        pages: row.get(15)?,
        publisher: row.get(16)?,
        url: row.get(17)?,
        starred: row.get::<_, i64>(18)? == 1,
        tags: row.get(19)?,
        version: row.get(20)?,
        canonical_json: row.get(21)?,
        provenance_json: row.get(22)?,
        field_locks_json: row.get(23)?,
        created_at: row.get(24)?,
        updated_at: row.get(25)?,
    })
}

pub fn query_items(conn: &Connection, query: &LibraryQuery) -> Result<LibraryPage, StorageError> {
    let limit = if query.limit == 0 {
        50
    } else if query.limit > 500 {
        500
    } else {
        query.limit
    };

    if let (Some(ymin), Some(ymax)) = (query.year_min, query.year_max) {
        if ymin > ymax {
            return Err(StorageError::InvalidQuery(
                "year_min must not exceed year_max".to_string(),
            ));
        }
    }

    let mut where_clauses: Vec<String> = vec!["trashed_at IS NULL".to_string()];
    let mut params: Vec<Value> = Vec::new();

    if let Some(ref doc_type) = query.document_type {
        let trimmed = doc_type.trim();
        if !trimmed.is_empty() {
            where_clauses.push("LOWER(COALESCE(document_type, '')) = ?".to_string());
            params.push(Value::Text(trimmed.to_lowercase()));
        }
    }

    if let Some(ref author) = query.author {
        let trimmed = author.trim();
        if !trimmed.is_empty() {
            where_clauses.push("instr(LOWER(COALESCE(authors_json, '')), ?) > 0".to_string());
            params.push(Value::Text(trimmed.to_lowercase()));
        }
    }

    if let Some(ymin) = query.year_min {
        where_clauses.push("year >= ?".to_string());
        params.push(Value::Integer(ymin));
    }

    if let Some(ymax) = query.year_max {
        where_clauses.push("year <= ?".to_string());
        params.push(Value::Integer(ymax));
    }

    if let Some(ref tag) = query.tag {
        let trimmed = tag.trim();
        if !trimmed.is_empty() {
            where_clauses.push(
                "EXISTS (SELECT 1 FROM item_tags it JOIN tags t ON t.id = it.tag_id WHERE it.item_id = library_items.id AND LOWER(t.name) = ?)".to_string()
            );
            params.push(Value::Text(trimmed.to_lowercase()));
        }
    }

    if let Some(collection_id) = query.collection_id {
        if collection_id <= 0 {
            return Err(StorageError::InvalidQuery(
                "collection_id must be positive".to_string(),
            ));
        }
        where_clauses.push(
            "EXISTS (SELECT 1 FROM item_collections ic WHERE ic.item_id = library_items.id AND ic.collection_id = ?)".to_string()
        );
        params.push(Value::Integer(collection_id));
    }

    if let Some(starred) = query.starred {
        where_clauses.push("starred = ?".to_string());
        params.push(Value::Integer(if starred { 1 } else { 0 }));
    }

    let filter_clauses = where_clauses.clone();
    let filter_params = params.clone();

    let sort_field = query.sort;
    let sort_order = query.order;
    let op = if sort_order == SortOrder::Desc {
        "<"
    } else {
        ">"
    };
    let sort_expr = sort_field.sql_expression();

    if let Some(ref cursor) = query.cursor {
        if cursor.id <= 0 {
            return Err(StorageError::InvalidQuery(
                "cursor has an invalid item id".to_string(),
            ));
        }
        match sort_field {
            SortField::Id => {
                let id_val = cursor.int_value.unwrap_or(cursor.id);
                where_clauses.push(format!("id {} ?", op));
                params.push(Value::Integer(id_val));
            }
            SortField::Year => {
                if cursor.year_null {
                    where_clauses
                        .push("((year IS NULL AND id > ?) OR year IS NOT NULL)".to_string());
                    params.push(Value::Integer(cursor.id));
                } else if let Some(year_val) = cursor.int_value {
                    where_clauses.push(format!(
                        "(year IS NOT NULL AND (year {} ? OR (year = ? AND id > ?)))",
                        op
                    ));
                    params.push(Value::Integer(year_val));
                    params.push(Value::Integer(year_val));
                    params.push(Value::Integer(cursor.id));
                } else {
                    return Err(StorageError::InvalidQuery(
                        "cursor has an invalid year key".to_string(),
                    ));
                }
            }
            _ => {
                if let Some(ref str_val) = cursor.string_value {
                    where_clauses.push(format!(
                        "({} {} ? OR ({} = ? AND id > ?))",
                        sort_expr, op, sort_expr
                    ));
                    params.push(Value::Text(str_val.clone()));
                    params.push(Value::Text(str_val.clone()));
                    params.push(Value::Integer(cursor.id));
                } else {
                    return Err(StorageError::InvalidQuery(
                        "cursor has an invalid string sort key".to_string(),
                    ));
                }
            }
        }
    }

    // Compute total count of matching items (independent of cursor/pagination)
    let mut count_sql = "SELECT COUNT(*) FROM library_items".to_string();
    if !filter_clauses.is_empty() {
        count_sql.push_str(" WHERE ");
        count_sql.push_str(&filter_clauses.join(" AND "));
    }
    let count_refs: Vec<&dyn rusqlite::ToSql> = filter_params
        .iter()
        .map(|p| p as &dyn rusqlite::ToSql)
        .collect();
    let total_count: i64 = conn
        .query_row(&count_sql, count_refs.as_slice(), |r| r.get(0))
        .unwrap_or(0);
    let total_count = usize::try_from(total_count).unwrap_or(0);

    let mut sql = format!("SELECT {} FROM library_items", LIBRARY_ITEM_SELECT);
    if !where_clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&where_clauses.join(" AND "));
    }

    let dir = sort_order.sql_direction();
    match sort_field {
        SortField::Year => {
            sql.push_str(&format!(
                " ORDER BY CASE WHEN year IS NULL THEN 0 ELSE 1 END ASC, year {}, id ASC",
                dir
            ));
        }
        SortField::Id => {
            sql.push_str(&format!(" ORDER BY id {}", dir));
        }
        _ => {
            sql.push_str(&format!(" ORDER BY {} {}, id ASC", sort_expr, dir));
        }
    }

    sql.push_str(" LIMIT ?");
    params.push(Value::Integer((limit + 1) as i64));

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> =
        params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
    let rows = stmt.query_map(param_refs.as_slice(), map_library_item_row)?;

    let mut items = Vec::new();
    for r in rows {
        items.push(r?);
    }

    let has_more = items.len() > limit;
    if has_more {
        items.truncate(limit);
    }

    let next_cursor = if has_more && !items.is_empty() {
        let last = &items[items.len() - 1];
        Some(create_cursor_for_item(last, sort_field))
    } else {
        None
    };

    Ok(LibraryPage {
        items,
        has_more,
        next_cursor,
        total_count,
    })
}

fn create_cursor_for_item(item: &LibraryItemRecord, sort: SortField) -> LibraryQueryCursor {
    match sort {
        SortField::Id => LibraryQueryCursor {
            string_value: None,
            int_value: Some(item.id),
            year_null: false,
            id: item.id,
        },
        SortField::Year => match item.year {
            Some(y) => LibraryQueryCursor {
                string_value: None,
                int_value: Some(y),
                year_null: false,
                id: item.id,
            },
            None => LibraryQueryCursor {
                string_value: None,
                int_value: None,
                year_null: true,
                id: item.id,
            },
        },
        SortField::Title => LibraryQueryCursor {
            string_value: Some(item.title.to_lowercase()),
            int_value: None,
            year_null: false,
            id: item.id,
        },
        SortField::Author => {
            let author_first = item
                .authors_json
                .as_deref()
                .and_then(|j| serde_json::from_str::<Vec<String>>(j).ok())
                .and_then(|v| v.into_iter().next())
                .unwrap_or_default()
                .to_lowercase();
            LibraryQueryCursor {
                string_value: Some(author_first),
                int_value: None,
                year_null: false,
                id: item.id,
            }
        }
        SortField::DocumentType => LibraryQueryCursor {
            string_value: Some(item.document_type.to_lowercase()),
            int_value: None,
            year_null: false,
            id: item.id,
        },
        SortField::Journal => LibraryQueryCursor {
            string_value: Some(item.journal.as_deref().unwrap_or("").to_lowercase()),
            int_value: None,
            year_null: false,
            id: item.id,
        },
        SortField::Publisher => LibraryQueryCursor {
            string_value: Some(item.publisher.as_deref().unwrap_or("").to_lowercase()),
            int_value: None,
            year_null: false,
            id: item.id,
        },
        SortField::CreatedAt => LibraryQueryCursor {
            string_value: Some(item.created_at.clone()),
            int_value: None,
            year_null: false,
            id: item.id,
        },
        SortField::UpdatedAt => LibraryQueryCursor {
            string_value: Some(item.updated_at.clone()),
            int_value: None,
            year_null: false,
            id: item.id,
        },
    }
}
