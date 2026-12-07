use rusqlite::Connection;

use crate::error::StorageError;
use crate::models::{OrphanedBlob, PurgeResult};

pub fn purge_all(conn: &mut Connection) -> Result<PurgeResult, StorageError> {
    let tx = conn.transaction()?;

    let count = |table: &str| {
        tx.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap_or(0)
    };
    let mut result = PurgeResult {
        documents: count("documents"),
        library_items: count("library_items"),
        metadata: count("metadata"),
        attachments: count("attachments"),
        revisions: count("revisions"),
        chunks: count("chunks"),
        processing_states: count("document_processing"),
        jobs: count("jobs"),
        collections: count("collections"),
        tags: count("tags"),
        notes: count("notes"),
        annotations: count("annotations"),
        citations: count("citation_edges"),
        enrichment_runs: count("enrichment_runs"),
        saved_searches: count("saved_searches"),
        external_files: count("external_files"),
        filename_proposals: count("filename_proposals"),
        duplicate_reviews: count("duplicate_reviews"),
        file_operations: count("file_operation_journal"),
        ..PurgeResult::default()
    };

    // Collect blobs
    {
        let mut blob_stmt = tx.prepare(
            r#"SELECT DISTINCT blob_path, sha256, size
               FROM attachments
               WHERE blob_path IS NOT NULL AND TRIM(blob_path) <> ''"#,
        )?;
        let blob_rows = blob_stmt.query_map([], |row| {
            Ok(OrphanedBlob {
                blob_path: row.get(0)?,
                sha256: row.get(1)?,
                size: row.get(2)?,
            })
        })?;

        for b in blob_rows {
            result.managed_blobs.push(b?);
        }
    }

    // Delete in dependency order
    let tables = [
        "file_operation_journal",
        "filename_proposals",
        "duplicate_reviews",
        "external_files",
        "document_processing",
        "enrichment_runs",
        "saved_searches",
        "jobs",
        "citation_edges",
        "annotations",
        "notes",
        "item_tags",
        "item_collections",
        "attachments",
        "chunks",
        "revisions",
        "metadata",
        "library_items",
        "documents",
        "collections",
        "tags",
    ];

    for table in tables {
        let _ = tx.execute(&format!("DELETE FROM {}", table), []);
    }

    // Rebuild FTS
    let _ = tx.execute("INSERT INTO items_fts(items_fts) VALUES('rebuild')", []);
    let _ = tx.execute("INSERT INTO chunks_fts(chunks_fts) VALUES('rebuild')", []);

    tx.commit()?;
    Ok(result)
}
