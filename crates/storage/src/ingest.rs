use rusqlite::types::Value;
use rusqlite::{params, Connection, Row};

use crate::attachments::ATTACHMENT_SELECT;
use crate::error::{validate_sha256, StorageError};
use crate::file_review::ensure_external_file;
use crate::library_query::{map_library_item_row, LIBRARY_ITEM_SELECT};
use crate::models::{
    AttachmentRecord, DocumentRecord, ExternalFileRecord, PersistAnalysisInput,
    PersistAttachmentInput, PersistAttachmentResult, PersistChunksInput, PersistIngestInput,
    PersistIngestResult, ProcessingStateRecord, RevisionRecord,
};

pub const DOCUMENT_SELECT: &str = "id, sha256, original_path, current_path, archived";

pub fn map_document_row(row: &Row) -> Result<DocumentRecord, rusqlite::Error> {
    Ok(DocumentRecord {
        id: row.get(0)?,
        sha256: row.get(1)?,
        original_path: row.get(2)?,
        current_path: row.get(3)?,
        archived: row.get::<_, i64>(4)? == 1,
    })
}

pub const REVISION_SELECT: &str = "id, document_id, extractor_version, source_hash, active";

pub fn map_revision_row(row: &Row) -> Result<RevisionRecord, rusqlite::Error> {
    Ok(RevisionRecord {
        id: row.get(0)?,
        document_id: row.get(1)?,
        extractor_version: row.get(2)?,
        source_hash: row.get(3)?,
        active: row.get::<_, i64>(4)? == 1,
    })
}

pub const PROCESSING_STATE_SELECT: &str =
    "document_id, item_id, metadata_status, chunk_status, chunk_error, updated_at";

pub fn map_processing_state_row(row: &Row) -> Result<ProcessingStateRecord, rusqlite::Error> {
    Ok(ProcessingStateRecord {
        document_id: row.get(0)?,
        item_id: row.get(1)?,
        metadata_status: row.get(2)?,
        chunk_status: row.get(3)?,
        chunk_error: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

pub fn persist_ingest(
    conn: &mut Connection,
    in_: &PersistIngestInput,
) -> Result<PersistIngestResult, StorageError> {
    validate_sha256(&in_.sha256)?;

    let canonical_json_str = serde_json::to_string(&in_.canonical_metadata)?;
    let prov = in_.provenance_json.as_deref().unwrap_or("{}");

    let tx = conn.transaction()?;

    // 1. Re-check if item already exists by hash
    let existing_item: Option<crate::models::LibraryItemRecord> = tx
        .query_row(
            &format!(
                "SELECT {} FROM library_items WHERE sha256 = ? LIMIT 1",
                LIBRARY_ITEM_SELECT
            ),
            params![in_.sha256],
            map_library_item_row,
        )
        .ok();

    if let Some(item) = existing_item {
        let doc: DocumentRecord = tx.query_row(
            &format!("SELECT {} FROM documents WHERE sha256 = ?", DOCUMENT_SELECT),
            params![in_.sha256],
            map_document_row,
        )?;

        let revision: Option<RevisionRecord> = tx
            .query_row(
                &format!(
                    "SELECT {} FROM revisions WHERE document_id = ? AND active = 1 LIMIT 1",
                    REVISION_SELECT
                ),
                params![doc.id],
                map_revision_row,
            )
            .ok();

        let attachment: Option<AttachmentRecord> = tx
            .query_row(
                &format!(
                    "SELECT {} FROM attachments WHERE document_id = ? LIMIT 1",
                    ATTACHMENT_SELECT
                ),
                params![doc.id],
                crate::attachments::map_attachment_row,
            )
            .ok();

        drop(tx);

        return Ok(PersistIngestResult {
            document: doc,
            revision,
            item,
            attachment,
            duplicate: true,
        });
    }

    // 2. Insert document
    tx.execute(
        r#"INSERT INTO documents (sha256, original_path, current_path, archived)
           VALUES (?, ?, ?, 0)
           ON CONFLICT(sha256) DO UPDATE SET current_path = excluded.current_path"#,
        params![in_.sha256, in_.original_path, in_.current_path],
    )?;

    let doc: DocumentRecord = tx.query_row(
        &format!("SELECT {} FROM documents WHERE sha256 = ?", DOCUMENT_SELECT),
        params![in_.sha256],
        map_document_row,
    )?;

    // 3. Insert metadata
    let authors_str = in_.authors.join(" ");
    let topics_str = in_.canonical_metadata.topics.join(" ");
    let id_str = serde_json::to_string(&in_.canonical_metadata.identifiers).unwrap_or_default();
    let abstract_str = in_.abstract_text.as_deref().unwrap_or("");

    tx.execute(
        r#"INSERT INTO metadata (document_id, canonical_json, schema_version, provenance_json, title, authors, topics, identifiers, abstract_text, searchable_text)
           VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?, '')
           ON CONFLICT(document_id) DO UPDATE SET
               canonical_json = excluded.canonical_json,
               schema_version = excluded.schema_version,
               provenance_json = excluded.provenance_json,
               title = excluded.title,
               authors = excluded.authors,
               topics = excluded.topics,
               identifiers = excluded.identifiers,
               abstract_text = excluded.abstract_text"#,
        params![
            doc.id,
            canonical_json_str,
            prov,
            in_.title,
            authors_str,
            topics_str,
            id_str,
            abstract_str,
        ],
    )?;

    // 4. Deactivate old revisions and insert active revision
    tx.execute(
        "UPDATE revisions SET active = 0 WHERE document_id = ?",
        params![doc.id],
    )?;
    tx.execute(
        r#"INSERT INTO revisions (document_id, extractor_version, source_hash, active)
           VALUES (?, ?, ?, 1)
           ON CONFLICT(document_id, extractor_version, source_hash) DO UPDATE SET active = 1"#,
        params![doc.id, in_.extractor_version, in_.source_hash],
    )?;

    let rev: RevisionRecord = tx.query_row(
        &format!(
            "SELECT {} FROM revisions WHERE document_id = ? AND extractor_version = ? AND source_hash = ?",
            REVISION_SELECT
        ),
        params![doc.id, in_.extractor_version, in_.source_hash],
        map_revision_row,
    )?;

    // 5. Insert chunks
    tx.execute("DELETE FROM chunks WHERE revision_id = ?", params![rev.id])?;
    {
        let mut chunk_stmt = tx.prepare(
            "INSERT INTO chunks (revision_id, ordinal, text, section, kind) VALUES (?, ?, ?, ?, ?)",
        )?;
        for ch in &in_.chunks {
            let section_str = if ch.section.is_empty() {
                None
            } else {
                Some(ch.section.join(" / "))
            };
            chunk_stmt.execute(params![
                rev.id,
                ch.ordinal as i64,
                ch.text,
                section_str,
                ch.kind.as_str(),
            ])?;
        }
    }

    // 6. Insert library item
    let authors_json_str = serde_json::to_string(&in_.authors).ok();
    let starred = if in_.starred { 1 } else { 0 };

    tx.execute(
        r#"INSERT INTO library_items (sha256, document_type, title, authors_json, year, doi, isbn, arxiv_id, pmid, pmcid, abstract_text, journal, volume, issue, pages, publisher, url, starred, tags, canonical_json, provenance_json, field_locks_json)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', ?, ?, '{}')"#,
        params![
            doc.sha256,
            in_.document_type,
            in_.title,
            authors_json_str,
            in_.year,
            in_.doi,
            in_.isbn,
            in_.arxiv_id,
            in_.pmid,
            in_.pmcid,
            in_.abstract_text,
            in_.journal,
            in_.volume,
            in_.issue,
            in_.pages,
            in_.publisher,
            in_.url,
            starred,
            canonical_json_str,
            prov,
        ],
    )?;

    let item_id = tx.last_insert_rowid();

    // Tags
    for tag_name in &in_.tags {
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
            params![item_id, tag_id],
        )?;
    }

    tx.execute(
        r#"UPDATE library_items SET tags = COALESCE((
            SELECT GROUP_CONCAT(name, ',') FROM (
                SELECT t.name AS name FROM item_tags it JOIN tags t ON t.id = it.tag_id
                WHERE it.item_id = ? ORDER BY lower(t.name), t.id
            )
        ), ''), updated_at = CURRENT_TIMESTAMP WHERE id = ?"#,
        params![item_id, item_id],
    )?;

    let item: crate::models::LibraryItemRecord = tx.query_row(
        &format!(
            "SELECT {} FROM library_items WHERE id = ?",
            LIBRARY_ITEM_SELECT
        ),
        params![item_id],
        map_library_item_row,
    )?;

    // 7. Insert attachment
    validate_sha256(&doc.sha256)?;
    tx.execute(
        r#"INSERT INTO attachments (document_id, path, mime_type, size, sha256, item_id, blob_path)
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
        params![
            doc.id,
            in_.attachment_path,
            in_.attachment_mime,
            in_.attachment_size,
            doc.sha256,
            item_id,
            in_.attachment_blob_path,
        ],
    )?;

    let att_id = tx.last_insert_rowid();
    let attachment: AttachmentRecord = tx.query_row(
        &format!("SELECT {} FROM attachments WHERE id = ?", ATTACHMENT_SELECT),
        params![att_id],
        crate::attachments::map_attachment_row,
    )?;

    // 8. Processing state
    tx.execute(
        r#"INSERT INTO document_processing (document_id, item_id, metadata_status, chunk_status, chunk_error)
           VALUES (?, ?, 'ready', 'chunked', NULL)
           ON CONFLICT(document_id) DO UPDATE SET item_id = excluded.item_id, metadata_status = 'ready', chunk_status = 'chunked', chunk_error = NULL, updated_at = CURRENT_TIMESTAMP"#,
        params![doc.id, item_id],
    )?;

    tx.commit()?;

    // If external file, record it
    if in_.external {
        let ext = ExternalFileRecord {
            document_id: doc.id,
            item_id,
            role: "document_source".to_string(),
            original_path: in_.current_path.clone(),
            current_path: in_.current_path.clone(),
            sha256: doc.sha256.clone(),
            size: in_.attachment_size,
            mtime_ns: in_.external_mtime_ns,
            path_version: 1,
            state: "active".to_string(),
            ..Default::default()
        };
        let _ = ensure_external_file(conn, &ext);
    }

    Ok(PersistIngestResult {
        document: doc,
        revision: Some(rev),
        item,
        attachment: Some(attachment),
        duplicate: false,
    })
}

pub fn persist_analysis(
    conn: &mut Connection,
    in_: &PersistAnalysisInput,
) -> Result<PersistIngestResult, StorageError> {
    let mut ingest_input = in_.ingest.clone();
    ingest_input.chunks = Vec::new();

    let result = persist_ingest(conn, &ingest_input)?;
    if !result.duplicate {
        set_chunk_status(conn, result.item.id, "pending", None)?;
    }
    Ok(result)
}

pub fn persist_chunks(
    conn: &mut Connection,
    in_: &PersistChunksInput,
) -> Result<RevisionRecord, StorageError> {
    if in_.document_id <= 0 || in_.item_id <= 0 {
        return Err(StorageError::Validation(
            "document and item IDs must be positive".to_string(),
        ));
    }
    validate_sha256(&in_.source_hash)?;

    let tx = conn.transaction()?;

    let (stored_item_id, stored_hash): (i64, Option<String>) = tx
        .query_row(
            "SELECT id, sha256 FROM library_items WHERE id = ?",
            params![in_.item_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                StorageError::NotFound(format!("item {}", in_.item_id))
            }
            other => StorageError::Sqlite(other),
        })?;

    if stored_item_id != in_.item_id
        || !stored_hash
            .as_deref()
            .unwrap_or("")
            .eq_ignore_ascii_case(&in_.source_hash)
    {
        return Err(StorageError::Validation(
            "chunk source does not match library item".to_string(),
        ));
    }

    let doc_hash: String = tx
        .query_row(
            "SELECT sha256 FROM documents WHERE id = ?",
            params![in_.document_id],
            |row| row.get(0),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                StorageError::NotFound(format!("document {}", in_.document_id))
            }
            other => StorageError::Sqlite(other),
        })?;

    if !doc_hash.eq_ignore_ascii_case(&in_.source_hash) {
        return Err(StorageError::Validation(
            "chunk source does not match document".to_string(),
        ));
    }

    tx.execute(
        "UPDATE revisions SET active = 0 WHERE document_id = ?",
        params![in_.document_id],
    )?;
    tx.execute(
        r#"INSERT INTO revisions (document_id, extractor_version, source_hash, active)
           VALUES (?, ?, ?, 1)
           ON CONFLICT(document_id, extractor_version, source_hash) DO UPDATE SET active = 1"#,
        params![in_.document_id, in_.extractor_version, in_.source_hash],
    )?;

    let rev: RevisionRecord = tx.query_row(
        &format!(
            "SELECT {} FROM revisions WHERE document_id = ? AND extractor_version = ? AND source_hash = ?",
            REVISION_SELECT
        ),
        params![in_.document_id, in_.extractor_version, in_.source_hash],
        map_revision_row,
    )?;

    tx.execute("DELETE FROM chunks WHERE revision_id = ?", params![rev.id])?;
    {
        let mut chunk_stmt = tx.prepare(
            "INSERT INTO chunks (revision_id, ordinal, text, section, kind) VALUES (?, ?, ?, ?, ?)",
        )?;
        for ch in &in_.chunks {
            let section_str = if ch.section.is_empty() {
                None
            } else {
                Some(ch.section.join(" / "))
            };
            chunk_stmt.execute(params![
                rev.id,
                ch.ordinal as i64,
                ch.text,
                section_str,
                ch.kind.as_str(),
            ])?;
        }
    }

    tx.execute(
        r#"INSERT INTO document_processing (document_id, item_id, metadata_status, chunk_status, chunk_error)
           VALUES (?, ?, 'ready', 'chunked', NULL)
           ON CONFLICT(document_id) DO UPDATE SET item_id = excluded.item_id, metadata_status = 'ready', chunk_status = 'chunked', chunk_error = NULL, updated_at = CURRENT_TIMESTAMP"#,
        params![in_.document_id, in_.item_id],
    )?;

    tx.commit()?;
    Ok(rev)
}

pub fn persist_attachment(
    conn: &mut Connection,
    in_: &PersistAttachmentInput,
) -> Result<PersistAttachmentResult, StorageError> {
    if in_.item_id <= 0 {
        return Err(StorageError::Validation("invalid item id".to_string()));
    }
    validate_sha256(&in_.sha256)?;

    let tx = conn.transaction()?;

    let item_exists: i64 = tx.query_row(
        "SELECT COUNT(*) FROM library_items WHERE id = ?",
        params![in_.item_id],
        |row| row.get(0),
    )?;

    if item_exists == 0 {
        return Err(StorageError::NotFound(format!("item {}", in_.item_id)));
    }

    // Check if attachment already exists on this item
    let existing_att: Option<AttachmentRecord> = tx
        .query_row(
            &format!(
                "SELECT {} FROM attachments WHERE item_id = ? AND sha256 = ? LIMIT 1",
                ATTACHMENT_SELECT
            ),
            params![in_.item_id, in_.sha256],
            crate::attachments::map_attachment_row,
        )
        .ok();

    if let Some(att) = existing_att {
        let doc: DocumentRecord = tx.query_row(
            &format!("SELECT {} FROM documents WHERE id = ?", DOCUMENT_SELECT),
            params![att.document_id],
            map_document_row,
        )?;

        let rev: Option<RevisionRecord> = tx
            .query_row(
                &format!(
                    "SELECT {} FROM revisions WHERE document_id = ? AND active = 1 LIMIT 1",
                    REVISION_SELECT
                ),
                params![doc.id],
                map_revision_row,
            )
            .ok();

        drop(tx);

        return Ok(PersistAttachmentResult {
            document: doc,
            revision: rev,
            attachment: att,
            duplicate: true,
        });
    }

    tx.execute(
        r#"INSERT INTO documents (sha256, original_path, current_path, archived)
           VALUES (?, ?, ?, 0)
           ON CONFLICT(sha256) DO UPDATE SET current_path = excluded.current_path"#,
        params![in_.sha256, in_.original_path, in_.current_path],
    )?;

    let doc: DocumentRecord = tx.query_row(
        &format!("SELECT {} FROM documents WHERE sha256 = ?", DOCUMENT_SELECT),
        params![in_.sha256],
        map_document_row,
    )?;

    tx.execute(
        "UPDATE revisions SET active = 0 WHERE document_id = ?",
        params![doc.id],
    )?;
    tx.execute(
        r#"INSERT INTO revisions (document_id, extractor_version, source_hash, active)
           VALUES (?, ?, ?, 1)
           ON CONFLICT(document_id, extractor_version, source_hash) DO UPDATE SET active = 1"#,
        params![doc.id, in_.extractor_version, in_.source_hash],
    )?;

    let rev: RevisionRecord = tx.query_row(
        &format!(
            "SELECT {} FROM revisions WHERE document_id = ? AND extractor_version = ? AND source_hash = ?",
            REVISION_SELECT
        ),
        params![doc.id, in_.extractor_version, in_.source_hash],
        map_revision_row,
    )?;

    tx.execute("DELETE FROM chunks WHERE revision_id = ?", params![rev.id])?;
    {
        let mut chunk_stmt = tx.prepare(
            "INSERT INTO chunks (revision_id, ordinal, text, section, kind) VALUES (?, ?, ?, ?, ?)",
        )?;
        for ch in &in_.chunks {
            let section_str = if ch.section.is_empty() {
                None
            } else {
                Some(ch.section.join(" / "))
            };
            chunk_stmt.execute(params![
                rev.id,
                ch.ordinal as i64,
                ch.text,
                section_str,
                ch.kind.as_str(),
            ])?;
        }
    }

    tx.execute(
        r#"INSERT INTO attachments (document_id, path, mime_type, size, sha256, item_id, blob_path)
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
        params![
            doc.id,
            in_.path,
            in_.mime_type,
            in_.size,
            doc.sha256,
            in_.item_id,
            in_.blob_path,
        ],
    )?;

    let att_id = tx.last_insert_rowid();
    let attachment: AttachmentRecord = tx.query_row(
        &format!("SELECT {} FROM attachments WHERE id = ?", ATTACHMENT_SELECT),
        params![att_id],
        crate::attachments::map_attachment_row,
    )?;

    tx.commit()?;

    Ok(PersistAttachmentResult {
        document: doc,
        revision: Some(rev),
        attachment,
        duplicate: false,
    })
}

pub fn get_processing_state(
    conn: &Connection,
    item_id: i64,
) -> Result<Option<ProcessingStateRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM document_processing WHERE item_id = ?",
        PROCESSING_STATE_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![item_id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_processing_state_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_processing_states(
    conn: &Connection,
    status: Option<&str>,
    limit: usize,
) -> Result<Vec<ProcessingStateRecord>, StorageError> {
    let lim = if limit == 0 || limit > 1000 {
        1000
    } else {
        limit
    };
    let mut sql = format!(
        "SELECT {} FROM document_processing",
        PROCESSING_STATE_SELECT
    );
    let mut params_vec: Vec<Value> = Vec::new();

    if let Some(st) = status {
        if !st.trim().is_empty() {
            sql.push_str(" WHERE chunk_status = ?");
            params_vec.push(Value::Text(st.to_string()));
        }
    }

    sql.push_str(" ORDER BY updated_at DESC, document_id DESC LIMIT ?");
    params_vec.push(Value::Integer(lim as i64));

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
        .iter()
        .map(|p| p as &dyn rusqlite::ToSql)
        .collect();
    let rows = stmt.query_map(param_refs.as_slice(), map_processing_state_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn set_chunk_status(
    conn: &Connection,
    item_id: i64,
    status: &str,
    chunk_error: Option<&str>,
) -> Result<(), StorageError> {
    if status.trim().is_empty() {
        return Err(StorageError::Validation(
            "chunk status cannot be empty".to_string(),
        ));
    }

    let affected = conn.execute(
        "UPDATE document_processing SET chunk_status = ?, chunk_error = ?, updated_at = CURRENT_TIMESTAMP WHERE item_id = ?",
        params![status, chunk_error, item_id],
    )?;

    if affected != 1 {
        return Err(StorageError::NotFound(format!(
            "processing state for item {}",
            item_id
        )));
    }
    Ok(())
}
