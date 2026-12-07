use nib_etl::metadata::DocumentType;
use nib_etl::{analyze_bytes, analyze_path, chunk_path_with_name, ExtractOptions};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::attachments::{detect_mime_type, save_blob_content, save_blob_file};
use crate::error::AppError;
use crate::ingest::{IngestRequest, IngestResult};
use crate::library::{canonical_from_item, get_item, map_row_to_item};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessingState {
    pub document_id: i64,
    pub item_id: i64,
    pub metadata_status: String,
    pub chunk_status: String,
    pub chunk_error: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkResult {
    pub item_id: i64,
    pub chunk_count: usize,
    pub section_count: usize,
    pub warnings: Vec<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    pub id: i64,
    pub document_id: i64,
    pub item_id: i64,
    pub revision_id: i64,
    pub ordinal: i64,
    pub text: String,
    pub section: Option<String>,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkPage {
    pub chunks: Vec<Chunk>,
    pub has_more: bool,
    pub next_after: i64,
}

fn map_processing_state_row(row: &Row) -> Result<ProcessingState, rusqlite::Error> {
    Ok(ProcessingState {
        document_id: row.get(0)?,
        item_id: row.get(1)?,
        metadata_status: row.get(2)?,
        chunk_status: row.get(3)?,
        chunk_error: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

pub fn get_processing_state(
    conn: &Connection,
    item_id: i64,
) -> Result<Option<ProcessingState>, AppError> {
    let state = conn
        .query_row(
            r#"SELECT document_id, item_id, metadata_status, chunk_status, chunk_error, updated_at
               FROM document_processing WHERE item_id = ?"#,
            params![item_id],
            map_processing_state_row,
        )
        .optional()?;
    Ok(state)
}

pub fn list_processing_states(
    conn: &Connection,
    status: Option<&str>,
    limit: usize,
) -> Result<Vec<ProcessingState>, AppError> {
    let limit_clamped = if limit == 0 { 50 } else { limit.min(500) };
    let mut states = Vec::new();

    if let Some(st) = status {
        let mut stmt = conn.prepare(
            r#"SELECT document_id, item_id, metadata_status, chunk_status, chunk_error, updated_at
               FROM document_processing WHERE chunk_status = ? ORDER BY updated_at DESC LIMIT ?"#,
        )?;
        let rows = stmt.query_map(params![st, limit_clamped as i64], map_processing_state_row)?;
        for r in rows {
            states.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            r#"SELECT document_id, item_id, metadata_status, chunk_status, chunk_error, updated_at
               FROM document_processing ORDER BY updated_at DESC LIMIT ?"#,
        )?;
        let rows = stmt.query_map(params![limit_clamped as i64], map_processing_state_row)?;
        for r in rows {
            states.push(r?);
        }
    }

    Ok(states)
}

pub fn list_item_chunks(
    conn: &Connection,
    item_id: i64,
    after: i64,
    limit: usize,
) -> Result<ChunkPage, AppError> {
    let limit = limit.clamp(1, 500);
    let sql = r#"
        SELECT c.id, d.id, li.id, c.revision_id, c.ordinal, c.text, c.section, c.kind
        FROM chunks c
        JOIN revisions r ON r.id = c.revision_id AND r.active = 1
        JOIN documents d ON d.id = r.document_id
        JOIN library_items li ON li.sha256 = d.sha256
        WHERE li.id = ? AND c.id > ?
        ORDER BY c.id ASC
        LIMIT ?
    "#;
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![item_id, after, (limit + 1) as i64], |row| {
        Ok(Chunk {
            id: row.get(0)?,
            document_id: row.get(1)?,
            item_id: row.get(2)?,
            revision_id: row.get(3)?,
            ordinal: row.get(4)?,
            text: row.get(5)?,
            section: row.get(6)?,
            kind: row.get(7)?,
        })
    })?;
    let mut chunks = Vec::new();
    for row in rows {
        chunks.push(row?);
    }
    let has_more = chunks.len() > limit;
    if has_more {
        chunks.pop();
    }
    let next_after = chunks.last().map(|chunk| chunk.id).unwrap_or(after);
    Ok(ChunkPage {
        chunks,
        has_more,
        next_after,
    })
}

pub fn get_chunk(conn: &Connection, id: i64) -> Result<Option<Chunk>, AppError> {
    let row = conn
        .query_row(
            r#"SELECT c.id, d.id, li.id, c.revision_id, c.ordinal, c.text, c.section, c.kind
               FROM chunks c
               JOIN revisions r ON r.id = c.revision_id
               JOIN documents d ON d.id = r.document_id
               JOIN library_items li ON li.sha256 = d.sha256
               WHERE c.id = ?"#,
            params![id],
            |row| {
                Ok(Chunk {
                    id: row.get(0)?,
                    document_id: row.get(1)?,
                    item_id: row.get(2)?,
                    revision_id: row.get(3)?,
                    ordinal: row.get(4)?,
                    text: row.get(5)?,
                    section: row.get(6)?,
                    kind: row.get(7)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

/// Analyze metadata from IngestRequest and register in database without chunking.
pub fn analyze_document(
    conn: &mut Connection,
    attachment_dir: &std::path::Path,
    req: &IngestRequest,
    options: &ExtractOptions,
) -> Result<IngestResult, AppError> {
    let (name, content_bytes, path_str) = match (&req.path, &req.content) {
        (Some(p), None) => {
            let path = std::path::Path::new(p);
            if !path.exists() {
                return Err(AppError::NotFound(format!("file {p}")));
            }
            let file_name = if req.name.is_empty() {
                path.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("document.pdf")
                    .to_string()
            } else {
                req.name.clone()
            };
            (file_name, None, Some(p.clone()))
        }
        (None, Some(bytes)) => {
            let file_name = if req.name.is_empty() {
                "document.pdf".to_string()
            } else {
                req.name.clone()
            };
            (file_name, Some(bytes.clone()), None)
        }
        _ => {
            return Err(AppError::InvalidInput(
                "provide either path or content in IngestRequest".to_string(),
            ))
        }
    };

    let (analyzed, sha256_hex, size_bytes, rel_blob_path) = if let Some(bytes) = content_bytes {
        let (hash_hex, size, rel_path) = save_blob_content(attachment_dir, &bytes)?;
        let analyzed = analyze_bytes(&name, &bytes, options)?;
        (analyzed, hash_hex, size, rel_path)
    } else {
        let p = path_str.as_ref().unwrap();
        let path = std::path::Path::new(p);
        let (hash_hex, size, rel_path) = if req.external {
            let mut hasher = sha2::Sha256::new();
            let mut file = std::fs::File::open(path)?;
            let mut buffer = [0_u8; 64 * 1024];
            let mut size = 0_i64;
            loop {
                let read = std::io::Read::read(&mut file, &mut buffer)?;
                if read == 0 {
                    break;
                }
                hasher.update(&buffer[..read]);
                size += read as i64;
            }
            let hash_hex = hex::encode(hasher.finalize());
            (hash_hex, size, p.clone())
        } else {
            save_blob_file(attachment_dir, path)?
        };
        let analyzed = analyze_path(path, options)?;
        (analyzed, hash_hex, size, rel_path)
    };

    // Check for existing document/library item
    let existing_item: Option<crate::library::LibraryItem> = conn
        .query_row(
            r#"SELECT id, sha256, document_type, title, authors_json, year,
                      doi, isbn, arxiv_id, pmid, pmcid, abstract_text, journal,
                      volume, issue, pages, publisher, url, tags, starred,
                      version, created_at, updated_at, canonical_json, provenance_json, field_locks_json
               FROM library_items WHERE sha256 = ?"#,
            params![sha256_hex],
            map_row_to_item,
        )
        .optional()?;

    if let Some(item) = existing_item {
        let doc_id: i64 = conn
            .query_row(
                "SELECT id FROM documents WHERE sha256 = ?",
                params![sha256_hex],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let state = get_processing_state(conn, item.id)?;
        let chunk_status = state
            .map(|s| s.chunk_status)
            .unwrap_or_else(|| "pending".to_string());
        let meta = canonical_from_item(&item);

        return Ok(IngestResult {
            job_id: 0,
            document_id: doc_id,
            item_id: item.id,
            sha256: sha256_hex,
            title: item.title,
            metadata: meta,
            warnings: vec!["duplicate detected by SHA-256 before analysis; ETL skipped".to_string()],
            duplicates: true,
            chunk_count: 0,
            section_count: 0,
            metadata_status: Some("ready".to_string()),
            chunk_status: Some(chunk_status),
        });
    }

    let meta = analyzed.metadata;
    let authors_json = serde_json::to_string(&meta.authors)?;
    let canonical_json = serde_json::to_string(&meta)?;
    let provenance_json = serde_json::to_string(&meta.provenance)?;
    let doc_type = meta
        .source_type
        .as_deref()
        .unwrap_or_else(|| DocumentType::Article.key());
    let mime_type = detect_mime_type(&name);

    let tx = conn.transaction()?;

    tx.execute(
        r#"INSERT INTO documents (sha256, original_path, current_path, archived)
           VALUES (?, ?, ?, 0)
           ON CONFLICT(sha256) DO UPDATE SET current_path = excluded.current_path;"#,
        params![sha256_hex, name, rel_blob_path],
    )?;
    let doc_id: i64 = tx.query_row(
        "SELECT id FROM documents WHERE sha256 = ?",
        params![sha256_hex],
        |r| r.get(0),
    )?;

    tx.execute(
        r#"INSERT INTO library_items (
            sha256, document_type, title, authors_json, year,
            doi, isbn, arxiv_id, pmid, pmcid,
            abstract_text, journal, volume, issue,
            pages, publisher, url, starred, tags,
            version, canonical_json, provenance_json, field_locks_json
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, '', 1, ?, ?, '{}');"#,
        params![
            sha256_hex,
            doc_type,
            meta.title,
            authors_json,
            meta.year,
            meta.doi,
            meta.isbn,
            meta.arxiv_id,
            meta.pmid,
            meta.pmcid,
            meta.abstract_text,
            meta.journal,
            meta.volume,
            meta.issue,
            meta.pages,
            meta.publisher,
            meta.url,
            canonical_json,
            provenance_json,
        ],
    )?;
    let item_id = tx.last_insert_rowid();

    tx.execute(
        r#"INSERT INTO attachments (document_id, item_id, path, mime_type, size, sha256, blob_path)
           VALUES (?, ?, ?, ?, ?, ?, ?);"#,
        params![
            doc_id,
            item_id,
            name,
            mime_type,
            size_bytes,
            sha256_hex,
            rel_blob_path
        ],
    )?;

    tx.execute(
        r#"INSERT INTO document_processing (document_id, item_id, metadata_status, chunk_status)
           VALUES (?, ?, 'ready', 'pending')
           ON CONFLICT(document_id) DO UPDATE SET
             item_id = excluded.item_id,
             metadata_status = 'ready',
             chunk_status = 'pending',
             chunk_error = NULL,
             updated_at = CURRENT_TIMESTAMP;"#,
        params![doc_id, item_id],
    )?;

    // If external file, record external_files entry
    if req.external {
        let mtime_ns = if let Some(p) = &path_str {
            std::fs::metadata(p)
                .and_then(|m| m.modified())
                .and_then(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_nanos() as i64)
                        .map_err(std::io::Error::other)
                })
                .unwrap_or(0)
        } else {
            0
        };

        tx.execute(
            r#"INSERT INTO external_files (document_id, role, original_path, current_path, sha256, size, mtime_ns, path_version, state)
               VALUES (?, 'document_source', ?, ?, ?, ?, ?, 1, 'active')
               ON CONFLICT(document_id, role) DO UPDATE SET
                 current_path = excluded.current_path,
                 sha256 = excluded.sha256,
                 size = excluded.size,
                 mtime_ns = excluded.mtime_ns,
                 state = 'active',
                 updated_at = CURRENT_TIMESTAMP;"#,
            params![doc_id, name, rel_blob_path, sha256_hex, size_bytes, mtime_ns],
        )?;
    }

    tx.commit()?;

    let warnings = analyzed
        .warnings
        .into_iter()
        .map(|w| format!("[{:?}]: {}", w.code, w.message))
        .collect();

    Ok(IngestResult {
        job_id: 0,
        document_id: doc_id,
        item_id,
        sha256: sha256_hex,
        title: meta.title.clone(),
        metadata: meta,
        warnings,
        duplicates: false,
        chunk_count: 0,
        section_count: 0,
        metadata_status: Some("ready".to_string()),
        chunk_status: Some("pending".to_string()),
    })
}

pub fn queue_chunking(
    conn: &mut Connection,
    item_id: i64,
) -> Result<Option<crate::jobs::JobView>, AppError> {
    let state = get_processing_state(conn, item_id)?
        .ok_or_else(|| AppError::NotFound(format!("item {item_id}")))?;

    if state.chunk_status == "chunked" {
        return Ok(None);
    }

    let payload = serde_json::json!({ "item_id": item_id }).to_string();

    conn.execute(
        r#"INSERT INTO jobs (item_id, kind, status, payload_json, priority, attempts)
           VALUES (?, 'chunk_document', 'pending', ?, 5, 0);"#,
        params![item_id, payload],
    )?;
    let job_id = conn.last_insert_rowid();

    conn.execute(
        "UPDATE document_processing SET chunk_status = 'queued', updated_at = CURRENT_TIMESTAMP WHERE item_id = ?;",
        params![item_id],
    )?;

    let job = crate::jobs::get_job(conn, job_id)?;
    Ok(job)
}

pub fn chunk_item(
    conn: &mut Connection,
    attachment_dir: &std::path::Path,
    item_id: i64,
    options: &ExtractOptions,
) -> Result<ChunkResult, AppError> {
    let item =
        get_item(conn, item_id)?.ok_or_else(|| AppError::NotFound(format!("item {item_id}")))?;
    let sha256_hex = item
        .sha256
        .ok_or_else(|| AppError::InvalidInput("item has no sha256".to_string()))?;

    let (doc_id, current_path, original_name): (i64, String, String) = conn.query_row(
        "SELECT id, current_path, original_path FROM documents WHERE sha256 = ?",
        params![sha256_hex],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;

    let source_path = if std::path::Path::new(&current_path).is_absolute() {
        std::path::PathBuf::from(&current_path)
    } else {
        attachment_dir.join(&current_path)
    };

    let chunked = if source_path.exists() {
        chunk_path_with_name(&source_path, &original_name, options)?
    } else {
        let att: Option<String> = conn
            .query_row(
                "SELECT path FROM attachments WHERE item_id = ? LIMIT 1",
                params![item_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(att_path) = att {
            let p = std::path::Path::new(&att_path);
            if p.exists() {
                chunk_path_with_name(p, &original_name, options)?
            } else {
                return Err(AppError::NotFound(format!(
                    "source file for document {doc_id} not found"
                )));
            }
        } else {
            return Err(AppError::NotFound(format!(
                "source file for document {doc_id} not found"
            )));
        }
    };

    let tx = conn.transaction()?;

    // Deactivate previous revisions
    tx.execute(
        "UPDATE revisions SET active = 0 WHERE document_id = ?;",
        params![doc_id],
    )?;

    tx.execute(
        r#"INSERT INTO revisions (document_id, extractor_version, source_hash, active)
           VALUES (?, ?, ?, 1)
           ON CONFLICT(document_id, extractor_version, source_hash) DO UPDATE SET active = 1;"#,
        params![doc_id, chunked.extractor_version, sha256_hex],
    )?;
    let rev_id: i64 = tx.query_row(
        "SELECT id FROM revisions WHERE document_id = ? AND extractor_version = ? AND source_hash = ?",
        params![doc_id, chunked.extractor_version, sha256_hex],
        |r| r.get(0),
    )?;

    tx.execute("DELETE FROM chunks WHERE revision_id = ?;", params![rev_id])?;

    {
        let mut stmt = tx.prepare(
            "INSERT INTO chunks (revision_id, ordinal, text, section, kind) VALUES (?, ?, ?, ?, ?);",
        )?;
        for chunk in &chunked.chunks {
            let section_str = if chunk.section.is_empty() {
                None
            } else {
                Some(chunk.section.join(" > "))
            };
            stmt.execute(params![
                rev_id,
                chunk.ordinal as i64,
                chunk.text,
                section_str,
                chunk.kind.as_str(),
            ])?;
        }
    }

    tx.execute(
        "UPDATE document_processing SET chunk_status = 'chunked', chunk_error = NULL, updated_at = CURRENT_TIMESTAMP WHERE item_id = ?;",
        params![item_id],
    )?;

    tx.commit()?;

    let warnings = chunked
        .warnings
        .into_iter()
        .map(|w| format!("[{:?}]: {}", w.code, w.message))
        .collect();

    Ok(ChunkResult {
        item_id,
        chunk_count: chunked.chunks.len(),
        section_count: chunked.sections.len(),
        warnings,
        status: "chunked".to_string(),
    })
}
