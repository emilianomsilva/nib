use std::path::Path;
use std::sync::Arc;

use hex::encode as hex_encode;
use nib_enrich::EnrichmentEngine;
use nib_etl::metadata::{CanonicalMetadata, DocumentType};
use nib_etl::{extract_bytes, extract_path, ExtractOptions};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::attachments::{detect_mime_type, save_blob_content, save_blob_file};
use crate::error::AppError;
use crate::library::{canonical_from_item, map_row_to_item};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IngestRequest {
    pub name: String,
    pub path: Option<String>,
    pub content: Option<Vec<u8>>,
    #[serde(default)]
    pub external: bool,
    #[serde(default)]
    pub no_enrich: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestResult {
    pub job_id: i64,
    pub document_id: i64,
    pub item_id: i64,
    pub sha256: String,
    pub title: String,
    pub metadata: CanonicalMetadata,
    pub warnings: Vec<String>,
    pub duplicates: bool,
    pub chunk_count: usize,
    pub section_count: usize,
    pub metadata_status: Option<String>,
    pub chunk_status: Option<String>,
}

/// Full end-to-end ingestion pipeline (extract metadata + chunks + optional enrich + persist).
pub async fn ingest_document(
    conn: &mut Connection,
    attachment_dir: &Path,
    req: &IngestRequest,
    options: &ExtractOptions,
    enricher: Option<Arc<EnrichmentEngine>>,
) -> Result<IngestResult, AppError> {
    let (name, content_bytes, path_str) = match (&req.path, &req.content) {
        (Some(p), None) => {
            let path = Path::new(p);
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

    let (extracted, sha256_hex, size_bytes, rel_blob_path) = if let Some(bytes) = content_bytes {
        let (hash_hex, size, rel_path) = save_blob_content(attachment_dir, &bytes)?;
        let extracted = extract_bytes(&name, &bytes, options)?;
        (extracted, hash_hex, size, rel_path)
    } else {
        let p = path_str.unwrap();
        let path = Path::new(&p);
        let (hash_hex, size, rel_path) = if req.external {
            let mut hasher = Sha256::new();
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
            let hash_hex = hex_encode(hasher.finalize());
            (hash_hex, size, p.clone())
        } else {
            save_blob_file(attachment_dir, path)?
        };
        let extracted = extract_path(path, options)?;
        (extracted, hash_hex, size, rel_path)
    };

    // Check for existing document/item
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

        let meta = canonical_from_item(&item);
        return Ok(IngestResult {
            job_id: 0,
            document_id: doc_id,
            item_id: item.id,
            sha256: sha256_hex,
            title: item.title,
            metadata: meta,
            warnings: vec![
                "duplicate detected by SHA-256 before extraction; ETL skipped".to_string(),
            ],
            duplicates: true,
            chunk_count: extracted.chunks.len(),
            section_count: extracted.sections.len(),
            metadata_status: Some("ready".to_string()),
            chunk_status: Some("chunked".to_string()),
        });
    }

    let mut meta = extracted.metadata;

    // Optional enrichment
    if !req.no_enrich {
        if let Some(eng) = enricher {
            if let Ok(outcome) = eng.enrich(&meta).await {
                meta = outcome.metadata;
            }
        }
    }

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

    // Deactivate previous revisions and insert new active revision
    tx.execute(
        "UPDATE revisions SET active = 0 WHERE document_id = ?;",
        params![doc_id],
    )?;

    tx.execute(
        r#"INSERT INTO revisions (document_id, extractor_version, source_hash, active)
           VALUES (?, ?, ?, 1)
           ON CONFLICT(document_id, extractor_version, source_hash) DO UPDATE SET active = 1;"#,
        params![doc_id, extracted.extractor_version, sha256_hex],
    )?;
    let rev_id: i64 = tx.query_row(
        "SELECT id FROM revisions WHERE document_id = ? AND extractor_version = ? AND source_hash = ?",
        params![doc_id, extracted.extractor_version, sha256_hex],
        |r| r.get(0),
    )?;

    tx.execute("DELETE FROM chunks WHERE revision_id = ?;", params![rev_id])?;

    {
        let mut stmt = tx.prepare(
            "INSERT INTO chunks (revision_id, ordinal, text, section, kind) VALUES (?, ?, ?, ?, ?);",
        )?;
        for chunk in &extracted.chunks {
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
        r#"INSERT INTO document_processing (document_id, item_id, metadata_status, chunk_status)
           VALUES (?, ?, 'ready', 'chunked')
           ON CONFLICT(document_id) DO UPDATE SET
             item_id = excluded.item_id,
             metadata_status = 'ready',
             chunk_status = 'chunked',
             chunk_error = NULL,
             updated_at = CURRENT_TIMESTAMP;"#,
        params![doc_id, item_id],
    )?;

    tx.commit()?;

    let warnings = extracted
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
        chunk_count: extracted.chunks.len(),
        section_count: extracted.sections.len(),
        metadata_status: Some("ready".to_string()),
        chunk_status: Some("chunked".to_string()),
    })
}
