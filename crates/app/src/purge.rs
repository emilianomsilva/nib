use std::fs;
use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PurgeReport {
    pub documents: i64,
    pub library_items: i64,
    pub metadata: i64,
    pub attachments: i64,
    pub revisions: i64,
    pub chunks: i64,
    pub processing_states: i64,
    pub jobs: i64,
    pub collections: i64,
    pub tags: i64,
    pub notes: i64,
    pub annotations: i64,
    pub citations: i64,
    pub enrichment_runs: i64,
    pub saved_searches: i64,
    pub external_files: i64,
    pub filename_proposals: i64,
    pub duplicate_reviews: i64,
    pub file_operations: i64,
    pub managed_blobs_removed: usize,
    pub index_rebuilt: bool,
    pub cleanup_errors: Vec<String>,
}

pub fn purge_all(
    conn: &mut Connection,
    attachment_dir: Option<&Path>,
) -> Result<PurgeReport, AppError> {
    let mut report = PurgeReport::default();

    let count_table = |conn: &Connection, table: &str| -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap_or(0)
    };

    report.documents = count_table(conn, "documents");
    report.library_items = count_table(conn, "library_items");
    report.metadata = count_table(conn, "metadata");
    report.attachments = count_table(conn, "attachments");
    report.revisions = count_table(conn, "revisions");
    report.chunks = count_table(conn, "chunks");
    report.processing_states = count_table(conn, "document_processing");
    report.jobs = count_table(conn, "jobs");
    report.collections = count_table(conn, "collections");
    report.tags = count_table(conn, "tags");
    report.notes = count_table(conn, "notes");
    report.annotations = count_table(conn, "annotations");
    report.citations = count_table(conn, "citation_edges");
    report.enrichment_runs = count_table(conn, "enrichment_runs");
    report.saved_searches = count_table(conn, "saved_searches");
    report.external_files = count_table(conn, "external_files");
    report.filename_proposals = count_table(conn, "filename_proposals");
    report.duplicate_reviews = count_table(conn, "duplicate_reviews");
    report.file_operations = count_table(conn, "file_operation_journal");

    let tx = conn.transaction()?;

    tx.execute_batch(
        r#"
        DELETE FROM file_operation_journal;
        DELETE FROM filename_proposals;
        DELETE FROM duplicate_reviews;
        DELETE FROM external_files;
        DELETE FROM saved_searches;
        DELETE FROM enrichment_runs;
        DELETE FROM citation_edges;
        DELETE FROM annotations;
        DELETE FROM notes;
        DELETE FROM item_tags;
        DELETE FROM tags;
        DELETE FROM item_collections;
        DELETE FROM collections;
        DELETE FROM jobs;
        DELETE FROM document_processing;
        DELETE FROM chunks;
        DELETE FROM revisions;
        DELETE FROM attachments;
        DELETE FROM metadata;
        DELETE FROM library_items;
        DELETE FROM documents;
        "#,
    )?;

    tx.commit()?;

    // Rebuild FTS
    if let Err(e) = crate::search::rebuild_fts(conn) {
        report.cleanup_errors.push(format!("rebuild FTS: {e}"));
    } else {
        report.index_rebuilt = true;
    }

    // Clean attachment blobs directory
    if let Some(att_dir) = attachment_dir {
        let blobs_dir = att_dir.join("blobs");
        if blobs_dir.exists() {
            if let Ok(entries) = fs::read_dir(&blobs_dir) {
                for entry in entries.flatten() {
                    if fs::remove_dir_all(entry.path()).is_ok() {
                        report.managed_blobs_removed += 1;
                    }
                }
            }
        }
    }

    Ok(report)
}
