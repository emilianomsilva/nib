use rusqlite::{params, Connection, Row};

use crate::error::StorageError;
use crate::models::{EnrichmentRunRecord, LibraryItemRecord, SavedSearchRecord};

pub const ENRICHMENT_RUN_SELECT: &str =
    "id, item_id, provider, mode, status, before_json, candidate_json, report_json, applied_json, created_at, applied_at";

pub fn map_enrichment_run_row(row: &Row) -> Result<EnrichmentRunRecord, rusqlite::Error> {
    Ok(EnrichmentRunRecord {
        id: row.get(0)?,
        item_id: row.get(1)?,
        provider: row.get(2)?,
        mode: row.get(3)?,
        status: row.get(4)?,
        before_json: row.get(5)?,
        candidate_json: row.get(6)?,
        report_json: row.get(7)?,
        applied_json: row.get(8)?,
        created_at: row.get(9)?,
        applied_at: row.get(10)?,
    })
}

pub fn insert_enrichment_run(
    conn: &Connection,
    run: &EnrichmentRunRecord,
) -> Result<EnrichmentRunRecord, StorageError> {
    conn.execute(
        r#"INSERT INTO enrichment_runs (item_id, provider, mode, status, before_json, candidate_json, report_json, applied_json)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?)"#,
        params![
            run.item_id,
            run.provider,
            run.mode,
            run.status,
            run.before_json,
            run.candidate_json,
            run.report_json,
            run.applied_json,
        ],
    )?;

    let id = conn.last_insert_rowid();
    get_enrichment_run(conn, id)?
        .ok_or_else(|| StorageError::NotFound(format!("enrichment run {}", id)))
}

pub fn get_enrichment_run(
    conn: &Connection,
    id: i64,
) -> Result<Option<EnrichmentRunRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM enrichment_runs WHERE id = ?",
        ENRICHMENT_RUN_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_enrichment_run_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_enrichment_runs_for_item(
    conn: &Connection,
    item_id: i64,
    limit: usize,
) -> Result<Vec<EnrichmentRunRecord>, StorageError> {
    let lim = if limit == 0 || limit > 200 { 20 } else { limit };
    let sql = format!(
        "SELECT {} FROM enrichment_runs WHERE item_id = ? ORDER BY id DESC LIMIT ?",
        ENRICHMENT_RUN_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![item_id, lim as i64], map_enrichment_run_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn apply_enrichment_atomic(
    conn: &mut Connection,
    item: &LibraryItemRecord,
    tags: &[String],
    expected_version: i64,
    run_id: i64,
    applied_json: &str,
) -> Result<(LibraryItemRecord, EnrichmentRunRecord), StorageError> {
    if run_id <= 0 {
        return Err(StorageError::Validation(
            "invalid enrichment run id".to_string(),
        ));
    }
    if serde_json::from_str::<serde_json::Value>(applied_json).is_err() {
        return Err(StorageError::Validation("invalid applied json".to_string()));
    }

    let tx = conn.transaction()?;

    let (run_item_id, status): (i64, String) = tx
        .query_row(
            "SELECT item_id, status FROM enrichment_runs WHERE id = ?",
            params![run_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                StorageError::NotFound(format!("enrichment run {}", run_id))
            }
            other => StorageError::Sqlite(other),
        })?;

    if run_item_id != item.id {
        return Err(StorageError::Validation(
            "enrichment run belongs to another item".to_string(),
        ));
    }
    if status != "preview" && status != "completed" {
        return Err(StorageError::Validation(
            "enrichment run is not applicable".to_string(),
        ));
    }

    // Update item with tags and version check
    let starred = if item.starred { 1 } else { 0 };
    let prov = if item.provenance_json.trim().is_empty() {
        "{}"
    } else {
        &item.provenance_json
    };
    let locks = if item.field_locks_json.trim().is_empty() {
        "{}"
    } else {
        &item.field_locks_json
    };

    let affected = tx.execute(
        r#"UPDATE library_items SET
            sha256 = ?, document_type = ?, title = ?, authors_json = ?, year = ?,
            doi = ?, isbn = ?, arxiv_id = ?, pmid = ?, pmcid = ?,
            abstract_text = ?, journal = ?, volume = ?, issue = ?, pages = ?,
            publisher = ?, url = ?, starred = ?, canonical_json = ?,
            provenance_json = ?, field_locks_json = ?, version = version + 1,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ? AND version = ?"#,
        params![
            item.sha256,
            item.document_type,
            item.title,
            item.authors_json,
            item.year,
            item.doi,
            item.isbn,
            item.arxiv_id,
            item.pmid,
            item.pmcid,
            item.abstract_text,
            item.journal,
            item.volume,
            item.issue,
            item.pages,
            item.publisher,
            item.url,
            starred,
            item.canonical_json,
            prov,
            locks,
            item.id,
            expected_version,
        ],
    )?;

    if affected == 0 {
        let current_version: i64 = tx
            .query_row(
                "SELECT version FROM library_items WHERE id = ?",
                params![item.id],
                |row| row.get(0),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    StorageError::NotFound(format!("item {}", item.id))
                }
                other => StorageError::Sqlite(other),
            })?;

        return Err(StorageError::VersionConflict {
            item_id: item.id,
            expected: expected_version,
            current: current_version,
        });
    }

    // Replace tags
    tx.execute("DELETE FROM item_tags WHERE item_id = ?", params![item.id])?;
    for tag_name in tags {
        let trimmed = tag_name.trim();
        if trimmed.is_empty() {
            continue;
        }
        tx.execute(
            "INSERT INTO tags (name) VALUES (?) ON CONFLICT(name) DO NOTHING",
            params![trimmed],
        )?;
        let tag_id: i64 = tx.query_row(
            "SELECT id FROM tags WHERE name = ?",
            params![trimmed],
            |row| row.get(0),
        )?;
        tx.execute(
            "INSERT INTO item_tags (item_id, tag_id) VALUES (?, ?) ON CONFLICT DO NOTHING",
            params![item.id, tag_id],
        )?;
    }

    tx.execute(
        r#"UPDATE library_items SET tags = COALESCE((
            SELECT GROUP_CONCAT(name, ',') FROM (
                SELECT t.name AS name FROM item_tags it JOIN tags t ON t.id = it.tag_id
                WHERE it.item_id = ? ORDER BY lower(t.name), t.id
            )
        ), ''), updated_at = CURRENT_TIMESTAMP WHERE id = ?"#,
        params![item.id, item.id],
    )?;

    // Update enrichment run status
    let run_affected = tx.execute(
        r#"UPDATE enrichment_runs SET status = 'applied', applied_json = ?, applied_at = CURRENT_TIMESTAMP
           WHERE id = ? AND item_id = ? AND status IN ('preview', 'completed')"#,
        params![applied_json, run_id, item.id],
    )?;

    if run_affected != 1 {
        return Err(StorageError::NotFound(format!("enrichment run {}", run_id)));
    }

    let updated_item: LibraryItemRecord = tx.query_row(
        &format!(
            "SELECT {} FROM library_items WHERE id = ?",
            crate::library_query::LIBRARY_ITEM_SELECT
        ),
        params![item.id],
        crate::library_query::map_library_item_row,
    )?;

    let applied_run: EnrichmentRunRecord = tx.query_row(
        &format!(
            "SELECT {} FROM enrichment_runs WHERE id = ?",
            ENRICHMENT_RUN_SELECT
        ),
        params![run_id],
        map_enrichment_run_row,
    )?;

    tx.commit()?;
    Ok((updated_item, applied_run))
}

pub const SAVED_SEARCH_SELECT: &str = "id, name, query_json, created_at, updated_at";

pub fn map_saved_search_row(row: &Row) -> Result<SavedSearchRecord, rusqlite::Error> {
    Ok(SavedSearchRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        query_json: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

pub fn create_saved_search(
    conn: &Connection,
    name: &str,
    query_json: &str,
) -> Result<SavedSearchRecord, StorageError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(StorageError::Validation(
            "saved search name cannot be empty".to_string(),
        ));
    }
    if serde_json::from_str::<serde_json::Value>(query_json).is_err() {
        return Err(StorageError::Validation("invalid query_json".to_string()));
    }

    conn.execute(
        "INSERT INTO saved_searches (name, query_json) VALUES (?, ?)",
        params![trimmed, query_json],
    )?;

    let id = conn.last_insert_rowid();
    get_saved_search(conn, id)?
        .ok_or_else(|| StorageError::NotFound(format!("saved search {}", id)))
}

pub fn get_saved_search(
    conn: &Connection,
    id: i64,
) -> Result<Option<SavedSearchRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM saved_searches WHERE id = ?",
        SAVED_SEARCH_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_saved_search_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_saved_searches(conn: &Connection) -> Result<Vec<SavedSearchRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM saved_searches ORDER BY lower(name), id",
        SAVED_SEARCH_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], map_saved_search_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn delete_saved_search(conn: &Connection, id: i64) -> Result<bool, StorageError> {
    let count = conn.execute("DELETE FROM saved_searches WHERE id = ?", params![id])?;
    Ok(count > 0)
}
