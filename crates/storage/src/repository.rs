use rusqlite::{params, Connection};
use std::path::Path;
use toth_etl::metadata::CanonicalMetadata;
use toth_etl::ExtractedChunk;

use crate::attachments::{
    add_attachment, delete_attachment, delete_blob_if_unreferenced, find_orphaned_blobs,
    get_attachment, list_attachments, list_attachments_by_item, save_attachment_blob,
    update_attachment,
};
use crate::enrichment::{
    apply_enrichment_atomic, create_saved_search, delete_saved_search, get_enrichment_run,
    get_saved_search, insert_enrichment_run, list_enrichment_runs_for_item, list_saved_searches,
};
use crate::error::{validate_sha256, StorageError};
use crate::file_review::{
    ensure_duplicate_review, ensure_external_file, get_duplicate_review,
    get_duplicate_review_by_pair, get_external_file, get_external_file_by_document,
    get_file_operation_journal, get_filename_proposal, insert_file_operation_journal,
    insert_filename_proposal, list_duplicate_reviews, list_external_files,
    list_file_operation_journals, list_filename_proposals, set_duplicate_review_resolution,
    set_external_file_state, set_filename_proposal_status, update_external_file_path,
    update_file_operation_journal,
};
use crate::ingest::{
    get_processing_state, list_processing_states, map_document_row, map_revision_row,
    persist_analysis, persist_attachment, persist_chunks, persist_ingest, set_chunk_status,
    DOCUMENT_SELECT, REVISION_SELECT,
};
use crate::jobs::{
    acquire_job, acquire_next_durable_job, acquire_next_job, complete_job, delete_job, fail_job,
    get_job, heartbeat_job, insert_job, list_jobs, queue_chunk_job, queue_job, recover_stale_jobs,
    retry_job,
};
use crate::library_query::{map_library_item_row, query_items, LIBRARY_ITEM_SELECT};
use crate::models::{
    AnnotationRecord, AttachmentInput, AttachmentRecord, ChunkRecord, ChunkSearchResult,
    CitationEdgeRecord, CollectionRecord, DocumentRecord, DuplicatePairRecord,
    DuplicateReviewRecord, EnrichmentRunRecord, ExternalFileRecord, FileOperationJournalRecord,
    FilenameProposalRecord, JobInput, JobRecord, LibraryItemRecord, LibraryPage, LibraryQuery,
    NoteRecord, OrphanedBlob, PersistAnalysisInput, PersistAttachmentInput,
    PersistAttachmentResult, PersistChunksInput, PersistIngestInput, PersistIngestResult,
    ProcessingStateRecord, PurgeResult, RevisionRecord, SavedSearchRecord, SearchResult, TagRecord,
};
use crate::purge::purge_all;

/// Mutable repository managing all Toth database transactions and tables.
pub struct StorageRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> StorageRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }

    pub fn conn(&self) -> &Connection {
        self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        self.conn
    }

    // ------------------------------------------------------------------------
    // Document & Metadata
    // ------------------------------------------------------------------------

    pub fn insert_document(
        &mut self,
        sha256: &str,
        original_path: &str,
        current_path: &str,
    ) -> Result<i64, StorageError> {
        validate_sha256(sha256)?;
        self.conn.execute(
            r#"INSERT INTO documents (sha256, original_path, current_path, archived)
               VALUES (?, ?, ?, 0)
               ON CONFLICT(sha256) DO UPDATE SET current_path = excluded.current_path"#,
            params![sha256, original_path, current_path],
        )?;

        let id: i64 = self.conn.query_row(
            "SELECT id FROM documents WHERE sha256 = ?",
            params![sha256],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn get_document(&self, id: i64) -> Result<Option<DocumentRecord>, StorageError> {
        let sql = format!("SELECT {} FROM documents WHERE id = ?", DOCUMENT_SELECT);
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_document_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_document_by_sha256(
        &self,
        sha256: &str,
    ) -> Result<Option<DocumentRecord>, StorageError> {
        validate_sha256(sha256)?;
        let sql = format!("SELECT {} FROM documents WHERE sha256 = ?", DOCUMENT_SELECT);
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![sha256])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_document_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn list_documents(
        &self,
        include_archived: bool,
    ) -> Result<Vec<DocumentRecord>, StorageError> {
        let sql = if include_archived {
            format!("SELECT {} FROM documents ORDER BY id", DOCUMENT_SELECT)
        } else {
            format!(
                "SELECT {} FROM documents WHERE archived = 0 ORDER BY id",
                DOCUMENT_SELECT
            )
        };
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], map_document_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn set_archive_document(&mut self, id: i64, archived: bool) -> Result<bool, StorageError> {
        let arch = if archived { 1 } else { 0 };
        let affected = self.conn.execute(
            "UPDATE documents SET archived = ? WHERE id = ?",
            params![arch, id],
        )?;
        Ok(affected > 0)
    }

    pub fn delete_document(&mut self, id: i64) -> Result<bool, StorageError> {
        let affected = self
            .conn
            .execute("DELETE FROM documents WHERE id = ?", params![id])?;
        Ok(affected > 0)
    }

    pub fn upsert_canonical_metadata(
        &mut self,
        doc_id: i64,
        meta: &CanonicalMetadata,
    ) -> Result<(), StorageError> {
        let canonical_json = serde_json::to_string(meta)?;
        let provenance_json = serde_json::to_string(&meta.provenance)?;
        let authors_str = meta.authors.join(", ");
        let topics_str = meta.topics.join(", ");
        let identifiers_str = serde_json::to_string(&meta.identifiers)?;

        let tx = self.conn.transaction()?;

        tx.execute(
            r#"INSERT INTO metadata (
                document_id, canonical_json, schema_version, provenance_json,
                title, authors, topics, identifiers, abstract_text, searchable_text
            ) VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(document_id) DO UPDATE SET
                canonical_json = excluded.canonical_json,
                provenance_json = excluded.provenance_json,
                title = excluded.title,
                authors = excluded.authors,
                topics = excluded.topics,
                identifiers = excluded.identifiers,
                abstract_text = excluded.abstract_text,
                searchable_text = excluded.searchable_text"#,
            params![
                doc_id,
                canonical_json,
                provenance_json,
                meta.title,
                authors_str,
                topics_str,
                identifiers_str,
                meta.abstract_text.as_deref().unwrap_or(""),
                format!(
                    "{} {} {}",
                    meta.title,
                    authors_str,
                    meta.abstract_text.as_deref().unwrap_or("")
                ),
            ],
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn get_metadata(&self, doc_id: i64) -> Result<Option<CanonicalMetadata>, StorageError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT canonical_json FROM metadata WHERE document_id = ?",
                params![doc_id],
                |row| row.get(0),
            )
            .ok();

        if let Some(json_str) = raw {
            let meta: CanonicalMetadata = serde_json::from_str(&json_str)?;
            Ok(Some(meta))
        } else {
            Ok(None)
        }
    }

    pub fn delete_metadata(&mut self, doc_id: i64) -> Result<bool, StorageError> {
        let count = self.conn.execute(
            "DELETE FROM metadata WHERE document_id = ?",
            params![doc_id],
        )?;
        Ok(count > 0)
    }

    // ------------------------------------------------------------------------
    // Revisions & Chunks
    // ------------------------------------------------------------------------

    pub fn create_revision(
        &mut self,
        doc_id: i64,
        extractor_version: &str,
        source_hash: &str,
    ) -> Result<i64, StorageError> {
        let tx = self.conn.transaction()?;

        tx.execute(
            "UPDATE revisions SET active = 0 WHERE document_id = ?",
            params![doc_id],
        )?;

        tx.execute(
            r#"INSERT INTO revisions (document_id, extractor_version, source_hash, active)
               VALUES (?, ?, ?, 1)
               ON CONFLICT(document_id, extractor_version, source_hash) DO UPDATE SET active = 1"#,
            params![doc_id, extractor_version, source_hash],
        )?;

        let rev_id: i64 = tx.query_row(
            "SELECT id FROM revisions WHERE document_id = ? AND extractor_version = ? AND source_hash = ?",
            params![doc_id, extractor_version, source_hash],
            |row| row.get(0),
        )?;

        tx.commit()?;
        Ok(rev_id)
    }

    pub fn get_revision(&self, id: i64) -> Result<Option<RevisionRecord>, StorageError> {
        let sql = format!("SELECT {} FROM revisions WHERE id = ?", REVISION_SELECT);
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_revision_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_active_revision(&self, doc_id: i64) -> Result<Option<RevisionRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM revisions WHERE document_id = ? AND active = 1 LIMIT 1",
            REVISION_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![doc_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_revision_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn list_revisions(&self, doc_id: i64) -> Result<Vec<RevisionRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM revisions WHERE document_id = ? ORDER BY id",
            REVISION_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![doc_id], map_revision_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_revision(&mut self, id: i64) -> Result<bool, StorageError> {
        let count = self
            .conn
            .execute("DELETE FROM revisions WHERE id = ?", params![id])?;
        Ok(count > 0)
    }

    pub fn add_chunk(
        &mut self,
        revision_id: i64,
        ordinal: i64,
        text: &str,
        section: Option<&str>,
        kind: &str,
    ) -> Result<ChunkRecord, StorageError> {
        self.conn.execute(
            "INSERT INTO chunks (revision_id, ordinal, text, section, kind) VALUES (?, ?, ?, ?, ?)",
            params![revision_id, ordinal, text, section, kind],
        )?;

        let id = self.conn.last_insert_rowid();
        Ok(ChunkRecord {
            id,
            revision_id,
            ordinal,
            text: text.to_string(),
            section: section.map(ToString::to_string),
            kind: kind.to_string(),
        })
    }

    pub fn get_chunk(&self, id: i64) -> Result<Option<ChunkRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, revision_id, ordinal, text, section, kind FROM chunks WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(ChunkRecord {
                id: row.get(0)?,
                revision_id: row.get(1)?,
                ordinal: row.get(2)?,
                text: row.get(3)?,
                section: row.get(4)?,
                kind: row.get(5)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_chunks(&self, revision_id: i64) -> Result<Vec<ChunkRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, revision_id, ordinal, text, section, kind FROM chunks WHERE revision_id = ? ORDER BY ordinal",
        )?;
        let rows = stmt.query_map(params![revision_id], |row| {
            Ok(ChunkRecord {
                id: row.get(0)?,
                revision_id: row.get(1)?,
                ordinal: row.get(2)?,
                text: row.get(3)?,
                section: row.get(4)?,
                kind: row.get(5)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn insert_chunks_batch(
        &mut self,
        revision_id: i64,
        chunks: &[ExtractedChunk],
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM chunks WHERE revision_id = ?",
            params![revision_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO chunks (revision_id, ordinal, text, section, kind) VALUES (?, ?, ?, ?, ?)",
            )?;
            for chunk in chunks {
                let section_str = if chunk.section.is_empty() {
                    None
                } else {
                    Some(chunk.section.join(" / "))
                };
                stmt.execute(params![
                    revision_id,
                    chunk.ordinal as i64,
                    chunk.text,
                    section_str,
                    chunk.kind.as_str(),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_chunk(&mut self, id: i64) -> Result<bool, StorageError> {
        let count = self
            .conn
            .execute("DELETE FROM chunks WHERE id = ?", params![id])?;
        Ok(count > 0)
    }

    // ------------------------------------------------------------------------
    // Library Items
    // ------------------------------------------------------------------------

    pub fn upsert_library_item(
        &mut self,
        sha256: Option<&str>,
        meta: &CanonicalMetadata,
    ) -> Result<i64, StorageError> {
        let authors_json = serde_json::to_string(&meta.authors)?;
        let canonical_json = serde_json::to_string(meta)?;
        let provenance_json = serde_json::to_string(&meta.provenance)?;
        let doc_type = meta.source_type.as_deref().unwrap_or("document");

        let tx = self.conn.transaction()?;

        let item_id: i64 = if let Some(hash) = sha256 {
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT id FROM library_items WHERE sha256 = ?",
                    params![hash],
                    |row| row.get(0),
                )
                .ok();

            if let Some(id) = existing {
                tx.execute(
                    r#"UPDATE library_items SET
                        document_type = ?, title = ?, authors_json = ?, year = ?,
                        doi = ?, isbn = ?, arxiv_id = ?, pmid = ?, pmcid = ?,
                        abstract_text = ?, journal = ?, volume = ?, issue = ?,
                        pages = ?, publisher = ?, url = ?, canonical_json = ?,
                        provenance_json = ?, updated_at = CURRENT_TIMESTAMP
                    WHERE id = ?"#,
                    params![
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
                        id,
                    ],
                )?;
                id
            } else {
                tx.execute(
                    r#"INSERT INTO library_items (
                        sha256, document_type, title, authors_json, year,
                        doi, isbn, arxiv_id, pmid, pmcid,
                        abstract_text, journal, volume, issue,
                        pages, publisher, url, canonical_json, provenance_json
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                    params![
                        hash,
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
                tx.last_insert_rowid()
            }
        } else {
            tx.execute(
                r#"INSERT INTO library_items (
                    document_type, title, authors_json, year,
                    doi, isbn, arxiv_id, pmid, pmcid,
                    abstract_text, journal, volume, issue,
                    pages, publisher, url, canonical_json, provenance_json
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                params![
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
            tx.last_insert_rowid()
        };

        tx.commit()?;
        Ok(item_id)
    }

    pub fn insert_library_item(&mut self, item: &LibraryItemRecord) -> Result<i64, StorageError> {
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

        self.conn.execute(
            r#"INSERT INTO library_items (
                sha256, document_type, title, authors_json, year,
                doi, isbn, arxiv_id, pmid, pmcid,
                abstract_text, journal, volume, issue, pages, publisher, url,
                starred, tags, canonical_json, provenance_json, field_locks_json
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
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
                item.tags,
                item.canonical_json,
                prov,
                locks,
            ],
        )?;

        Ok(self.conn.last_insert_rowid())
    }

    pub fn insert_library_item_with_tags(
        &mut self,
        item: &LibraryItemRecord,
        tags: &[String],
    ) -> Result<LibraryItemRecord, StorageError> {
        let tx = self.conn.transaction()?;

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

        tx.execute(
            r#"INSERT INTO library_items (
                sha256, document_type, title, authors_json, year,
                doi, isbn, arxiv_id, pmid, pmcid,
                abstract_text, journal, volume, issue, pages, publisher, url,
                starred, tags, canonical_json, provenance_json, field_locks_json
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', ?, ?, ?)"#,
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
            ],
        )?;

        let item_id = tx.last_insert_rowid();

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

        let created: LibraryItemRecord = tx.query_row(
            &format!(
                "SELECT {} FROM library_items WHERE id = ?",
                LIBRARY_ITEM_SELECT
            ),
            params![item_id],
            map_library_item_row,
        )?;

        tx.commit()?;
        Ok(created)
    }

    pub fn insert_library_items_batch(
        &mut self,
        items: &[(LibraryItemRecord, Vec<String>)],
    ) -> Result<Vec<LibraryItemRecord>, StorageError> {
        let mut out = Vec::new();
        for (item, tags) in items {
            let created = self.insert_library_item_with_tags(item, tags)?;
            out.push(created);
        }
        Ok(out)
    }

    pub fn get_library_item_by_id(
        &self,
        item_id: i64,
    ) -> Result<Option<LibraryItemRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM library_items WHERE id = ?",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![item_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_library_item_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_library_item_by_sha256(
        &self,
        sha256: &str,
    ) -> Result<Option<LibraryItemRecord>, StorageError> {
        validate_sha256(sha256)?;
        let sql = format!(
            "SELECT {} FROM library_items WHERE sha256 = ? LIMIT 1",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![sha256])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_library_item_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn list_library_items(&self) -> Result<Vec<LibraryItemRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM library_items ORDER BY id",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], map_library_item_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_library_items_page(
        &self,
        after_id: i64,
        limit: usize,
    ) -> Result<LibraryPage, StorageError> {
        let q = LibraryQuery {
            limit,
            sort: crate::models::SortField::Id,
            order: crate::models::SortOrder::Asc,
            cursor: if after_id > 0 {
                Some(crate::models::LibraryQueryCursor {
                    string_value: None,
                    int_value: Some(after_id),
                    year_null: false,
                    id: after_id,
                })
            } else {
                None
            },
            ..Default::default()
        };
        self.query_items(&q)
    }

    pub fn list_library_items_offset(
        &self,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<LibraryItemRecord>, StorageError> {
        let lim = if limit == 0 || limit > 500 { 50 } else { limit };
        let sql = format!(
            "SELECT {} FROM library_items ORDER BY id LIMIT ? OFFSET ?",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![lim as i64, offset as i64], map_library_item_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn update_library_item(
        &mut self,
        item: &LibraryItemRecord,
    ) -> Result<LibraryItemRecord, StorageError> {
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

        let affected = self.conn.execute(
            r#"UPDATE library_items SET
                sha256 = ?, document_type = ?, title = ?, authors_json = ?, year = ?,
                doi = ?, isbn = ?, arxiv_id = ?, pmid = ?, pmcid = ?,
                abstract_text = ?, journal = ?, volume = ?, issue = ?, pages = ?,
                publisher = ?, url = ?, starred = ?, canonical_json = COALESCE(?, canonical_json),
                provenance_json = ?, field_locks_json = ?, version = version + 1,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?"#,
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
            ],
        )?;

        if affected == 0 {
            return Err(StorageError::NotFound(format!("item {}", item.id)));
        }

        self.get_library_item_by_id(item.id)?
            .ok_or_else(|| StorageError::NotFound(format!("item {}", item.id)))
    }

    pub fn update_library_item_versioned(
        &mut self,
        item: &LibraryItemRecord,
        expected_version: i64,
    ) -> Result<LibraryItemRecord, StorageError> {
        if expected_version <= 0 {
            return Err(StorageError::Validation(
                "expected version must be positive".to_string(),
            ));
        }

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

        let affected = self.conn.execute(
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
            let current_version: Option<i64> = self
                .conn
                .query_row(
                    "SELECT version FROM library_items WHERE id = ?",
                    params![item.id],
                    |row| row.get(0),
                )
                .ok();

            if let Some(cur) = current_version {
                return Err(StorageError::VersionConflict {
                    item_id: item.id,
                    expected: expected_version,
                    current: cur,
                });
            } else {
                return Err(StorageError::NotFound(format!("item {}", item.id)));
            }
        }

        self.get_library_item_by_id(item.id)?
            .ok_or_else(|| StorageError::NotFound(format!("item {}", item.id)))
    }

    pub fn update_library_item_with_tags_versioned(
        &mut self,
        item: &LibraryItemRecord,
        tags: &[String],
        expected_version: i64,
    ) -> Result<LibraryItemRecord, StorageError> {
        let _ = self.update_library_item_versioned(item, expected_version)?;
        self.replace_item_tags(item.id, tags)?;
        self.get_library_item_by_id(item.id)?
            .ok_or_else(|| StorageError::NotFound(format!("item {}", item.id)))
    }

    pub fn delete_library_item(&mut self, item_id: i64) -> Result<bool, StorageError> {
        let rows = self
            .conn
            .execute("DELETE FROM library_items WHERE id = ?", params![item_id])?;
        Ok(rows > 0)
    }

    pub fn get_item_count(&self) -> Result<i64, StorageError> {
        self.count_library_items()
    }

    pub fn count_library_items(&self) -> Result<i64, StorageError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM library_items", [], |row| row.get(0))?;
        Ok(count)
    }

    pub fn merge_library_items(
        &mut self,
        primary: &LibraryItemRecord,
        duplicate_id: i64,
    ) -> Result<LibraryItemRecord, StorageError> {
        if primary.id <= 0 || duplicate_id <= 0 || primary.id == duplicate_id {
            return Err(StorageError::Validation("invalid merge IDs".to_string()));
        }

        let tx = self.conn.transaction()?;

        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM library_items WHERE id = ?",
            params![duplicate_id],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Err(StorageError::NotFound(format!("item {}", duplicate_id)));
        }

        let starred = if primary.starred { 1 } else { 0 };
        let prov = if primary.provenance_json.trim().is_empty() {
            "{}"
        } else {
            &primary.provenance_json
        };
        let locks = if primary.field_locks_json.trim().is_empty() {
            "{}"
        } else {
            &primary.field_locks_json
        };

        tx.execute(
            r#"UPDATE library_items SET
                sha256 = ?, document_type = ?, title = ?, authors_json = ?, year = ?,
                doi = ?, isbn = ?, arxiv_id = ?, pmid = ?, pmcid = ?,
                abstract_text = ?, journal = ?, volume = ?, issue = ?, pages = ?,
                publisher = ?, url = ?, starred = ?, canonical_json = COALESCE(?, canonical_json),
                provenance_json = ?, field_locks_json = ?, version = version + 1,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?"#,
            params![
                primary.sha256,
                primary.document_type,
                primary.title,
                primary.authors_json,
                primary.year,
                primary.doi,
                primary.isbn,
                primary.arxiv_id,
                primary.pmid,
                primary.pmcid,
                primary.abstract_text,
                primary.journal,
                primary.volume,
                primary.issue,
                primary.pages,
                primary.publisher,
                primary.url,
                starred,
                primary.canonical_json,
                prov,
                locks,
                primary.id,
            ],
        )?;

        // Move tags, collections, notes, annotations, attachments, citations
        tx.execute(
            "INSERT OR IGNORE INTO item_tags (item_id, tag_id) SELECT ?, tag_id FROM item_tags WHERE item_id = ?",
            params![primary.id, duplicate_id],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO item_collections (item_id, collection_id) SELECT ?, collection_id FROM item_collections WHERE item_id = ?",
            params![primary.id, duplicate_id],
        )?;
        tx.execute(
            "UPDATE notes SET item_id = ?, updated_at = CURRENT_TIMESTAMP WHERE item_id = ?",
            params![primary.id, duplicate_id],
        )?;
        tx.execute(
            "UPDATE annotations SET item_id = ? WHERE item_id = ?",
            params![primary.id, duplicate_id],
        )?;

        tx.execute(
            "DELETE FROM attachments WHERE item_id = ? AND EXISTS (SELECT 1 FROM attachments p WHERE p.item_id = ? AND p.sha256 = attachments.sha256)",
            params![duplicate_id, primary.id],
        )?;
        tx.execute(
            "UPDATE attachments SET item_id = ? WHERE item_id = ?",
            params![primary.id, duplicate_id],
        )?;

        tx.execute(
            "INSERT OR IGNORE INTO citation_edges (citing_item_id, cited_item_id) SELECT ?, cited_item_id FROM citation_edges WHERE citing_item_id = ? AND cited_item_id <> ?",
            params![primary.id, duplicate_id, primary.id],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO citation_edges (citing_item_id, cited_item_id) SELECT citing_item_id, ? FROM citation_edges WHERE cited_item_id = ? AND citing_item_id <> ?",
            params![primary.id, duplicate_id, primary.id],
        )?;
        tx.execute(
            "DELETE FROM citation_edges WHERE citing_item_id = ? OR cited_item_id = ?",
            params![duplicate_id, duplicate_id],
        )?;

        tx.execute(
            "DELETE FROM library_items WHERE id = ?",
            params![duplicate_id],
        )?;

        let updated: LibraryItemRecord = tx.query_row(
            &format!(
                "SELECT {} FROM library_items WHERE id = ?",
                LIBRARY_ITEM_SELECT
            ),
            params![primary.id],
            map_library_item_row,
        )?;

        tx.commit()?;
        Ok(updated)
    }

    pub fn find_duplicate_pairs(
        &self,
        limit: usize,
    ) -> Result<Vec<DuplicatePairRecord>, StorageError> {
        let lim = if limit == 0 || limit > 10000 {
            1000
        } else {
            limit
        };
        let sql = r#"WITH pairs AS (
            SELECT a.id AS a_id, b.id AS b_id, 'doi' AS reason
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.doi IS NOT NULL AND a.doi <> '' AND LOWER(a.doi) = LOWER(b.doi)
            UNION ALL
            SELECT a.id, b.id, 'isbn'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.isbn IS NOT NULL AND a.isbn <> '' AND LOWER(a.isbn) = LOWER(b.isbn)
            UNION ALL
            SELECT a.id, b.id, 'pmid'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.pmid IS NOT NULL AND a.pmid <> '' AND a.pmid = b.pmid
            UNION ALL
            SELECT a.id, b.id, 'arxiv'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.arxiv_id IS NOT NULL AND a.arxiv_id <> '' AND LOWER(a.arxiv_id) = LOWER(b.arxiv_id)
            UNION ALL
            SELECT a.id, b.id, 'pmcid'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.pmcid IS NOT NULL AND a.pmcid <> '' AND a.pmcid = b.pmcid
            UNION ALL
            SELECT a.id, b.id, 'title_year'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.year IS NOT NULL AND a.year = b.year AND a.title <> '' AND a.title = b.title COLLATE NOCASE
        )
        SELECT a_id, b_id, MIN(reason) FROM pairs GROUP BY a_id, b_id ORDER BY a_id, b_id LIMIT ?"#;

        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![lim as i64], |row| {
            Ok(DuplicatePairRecord {
                item_a_id: row.get(0)?,
                item_b_id: row.get(1)?,
                reason: row.get(2)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // ------------------------------------------------------------------------
    // Collections
    // ------------------------------------------------------------------------

    pub fn create_collection(
        &mut self,
        name: &str,
        description: Option<&str>,
        parent_id: Option<i64>,
    ) -> Result<CollectionRecord, StorageError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Validation(
                "collection name cannot be empty".to_string(),
            ));
        }

        self.conn.execute(
            "INSERT INTO collections (name, description, parent_id) VALUES (?, ?, ?)",
            params![trimmed, description, parent_id],
        )?;

        let id = self.conn.last_insert_rowid();
        self.get_collection(id)?
            .ok_or_else(|| StorageError::NotFound(format!("collection {}", id)))
    }

    pub fn get_collection(&self, id: i64) -> Result<Option<CollectionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, parent_id, created_at FROM collections WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(CollectionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                parent_id: row.get(3)?,
                created_at: row.get(4)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_collections(&self) -> Result<Vec<CollectionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, parent_id, created_at FROM collections ORDER BY id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(CollectionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                parent_id: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_collection(&mut self, id: i64) -> Result<bool, StorageError> {
        let count = self
            .conn
            .execute("DELETE FROM collections WHERE id = ?", params![id])?;
        Ok(count > 0)
    }

    pub fn add_item_to_collection(
        &mut self,
        item_id: i64,
        collection_id: i64,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO item_collections (item_id, collection_id) VALUES (?, ?) ON CONFLICT DO NOTHING",
            params![item_id, collection_id],
        )?;
        Ok(())
    }

    pub fn remove_item_from_collection(
        &mut self,
        item_id: i64,
        collection_id: i64,
    ) -> Result<bool, StorageError> {
        let count = self.conn.execute(
            "DELETE FROM item_collections WHERE item_id = ? AND collection_id = ?",
            params![item_id, collection_id],
        )?;
        Ok(count > 0)
    }

    pub fn get_item_collections(
        &self,
        item_id: i64,
    ) -> Result<Vec<CollectionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"SELECT c.id, c.name, c.description, c.parent_id, c.created_at
               FROM collections c JOIN item_collections ic ON c.id = ic.collection_id
               WHERE ic.item_id = ? ORDER BY c.id"#,
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(CollectionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                parent_id: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_item_collection_ids(&self, item_id: i64) -> Result<Vec<i64>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT collection_id FROM item_collections WHERE item_id = ? ORDER BY collection_id",
        )?;
        let rows = stmt.query_map(params![item_id], |row| row.get(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // ------------------------------------------------------------------------
    // Tags
    // ------------------------------------------------------------------------

    pub fn create_tag(&mut self, name: &str) -> Result<TagRecord, StorageError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Validation(
                "tag name cannot be empty".to_string(),
            ));
        }

        self.conn.execute(
            "INSERT INTO tags (name) VALUES (?) ON CONFLICT(name) DO NOTHING",
            params![trimmed],
        )?;

        self.get_tag_by_name(trimmed)?
            .ok_or_else(|| StorageError::NotFound(format!("tag {}", trimmed)))
    }

    pub fn get_tag_by_name(&self, name: &str) -> Result<Option<TagRecord>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_at FROM tags WHERE name = ?")?;
        let mut rows = stmt.query(params![name.trim()])?;
        if let Some(row) = rows.next()? {
            Ok(Some(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn get_tag(&self, id: i64) -> Result<Option<TagRecord>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_at FROM tags WHERE id = ?")?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_tags(&self) -> Result<Vec<TagRecord>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_at FROM tags ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_tag(&mut self, id: i64) -> Result<bool, StorageError> {
        let count = self
            .conn
            .execute("DELETE FROM tags WHERE id = ?", params![id])?;
        Ok(count > 0)
    }

    pub fn add_tag_to_item(&mut self, item_id: i64, tag_id: i64) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO item_tags (item_id, tag_id) VALUES (?, ?) ON CONFLICT DO NOTHING",
            params![item_id, tag_id],
        )?;
        Ok(())
    }

    pub fn remove_tag_from_item(
        &mut self,
        item_id: i64,
        tag_id: i64,
    ) -> Result<bool, StorageError> {
        let count = self.conn.execute(
            "DELETE FROM item_tags WHERE item_id = ? AND tag_id = ?",
            params![item_id, tag_id],
        )?;
        Ok(count > 0)
    }

    pub fn get_item_tags(&self, item_id: i64) -> Result<Vec<TagRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"SELECT t.id, t.name, t.created_at
               FROM tags t JOIN item_tags it ON t.id = it.tag_id
               WHERE it.item_id = ? ORDER BY t.id"#,
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn replace_item_tags(
        &mut self,
        item_id: i64,
        tag_names: &[String],
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM item_tags WHERE item_id = ?", params![item_id])?;

        for name in tag_names {
            let trimmed = name.trim();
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

        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------------------
    // Notes
    // ------------------------------------------------------------------------

    pub fn create_note(&mut self, item_id: i64, content: &str) -> Result<NoteRecord, StorageError> {
        self.conn.execute(
            "INSERT INTO notes (item_id, content) VALUES (?, ?)",
            params![item_id, content],
        )?;
        let id = self.conn.last_insert_rowid();
        self.get_note(id)?
            .ok_or_else(|| StorageError::NotFound(format!("note {}", id)))
    }

    pub fn get_note(&self, id: i64) -> Result<Option<NoteRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, content, created_at, updated_at FROM notes WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(NoteRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                content: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_notes_for_item(&self, item_id: i64) -> Result<Vec<NoteRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, content, created_at, updated_at FROM notes WHERE item_id = ? ORDER BY id",
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(NoteRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                content: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn update_note(&mut self, id: i64, content: &str) -> Result<NoteRecord, StorageError> {
        let affected = self.conn.execute(
            "UPDATE notes SET content = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
            params![content, id],
        )?;
        if affected == 0 {
            return Err(StorageError::NotFound(format!("note {}", id)));
        }
        self.get_note(id)?
            .ok_or_else(|| StorageError::NotFound(format!("note {}", id)))
    }

    pub fn delete_note(&mut self, id: i64) -> Result<bool, StorageError> {
        let count = self
            .conn
            .execute("DELETE FROM notes WHERE id = ?", params![id])?;
        Ok(count > 0)
    }

    // ------------------------------------------------------------------------
    // Annotations
    // ------------------------------------------------------------------------

    pub fn create_annotation(
        &mut self,
        item_id: i64,
        page: Option<i64>,
        highlight: Option<&str>,
        comment: Option<&str>,
        bbox_json: Option<&str>,
    ) -> Result<AnnotationRecord, StorageError> {
        self.conn.execute(
            "INSERT INTO annotations (item_id, page, highlight, comment, bbox_json) VALUES (?, ?, ?, ?, ?)",
            params![item_id, page, highlight, comment, bbox_json],
        )?;
        let id = self.conn.last_insert_rowid();
        self.get_annotation(id)?
            .ok_or_else(|| StorageError::NotFound(format!("annotation {}", id)))
    }

    pub fn get_annotation(&self, id: i64) -> Result<Option<AnnotationRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, page, highlight, comment, bbox_json, created_at FROM annotations WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(AnnotationRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                page: row.get(2)?,
                highlight: row.get(3)?,
                comment: row.get(4)?,
                bbox_json: row.get(5)?,
                created_at: row.get(6)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_annotations_for_item(
        &self,
        item_id: i64,
    ) -> Result<Vec<AnnotationRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, page, highlight, comment, bbox_json, created_at FROM annotations WHERE item_id = ? ORDER BY id",
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(AnnotationRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                page: row.get(2)?,
                highlight: row.get(3)?,
                comment: row.get(4)?,
                bbox_json: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_annotation(&mut self, id: i64) -> Result<bool, StorageError> {
        let count = self
            .conn
            .execute("DELETE FROM annotations WHERE id = ?", params![id])?;
        Ok(count > 0)
    }

    // ------------------------------------------------------------------------
    // Citations
    // ------------------------------------------------------------------------

    pub fn create_citation_edge(
        &mut self,
        citing_item_id: i64,
        cited_item_id: i64,
    ) -> Result<CitationEdgeRecord, StorageError> {
        self.conn.execute(
            "INSERT INTO citation_edges (citing_item_id, cited_item_id) VALUES (?, ?)",
            params![citing_item_id, cited_item_id],
        )?;
        let id = self.conn.last_insert_rowid();
        self.get_citation_edge(id)?
            .ok_or_else(|| StorageError::NotFound(format!("citation edge {}", id)))
    }

    pub fn get_citation_edge(&self, id: i64) -> Result<Option<CitationEdgeRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, citing_item_id, cited_item_id, created_at FROM citation_edges WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(CitationEdgeRecord {
                id: row.get(0)?,
                citing_item_id: row.get(1)?,
                cited_item_id: row.get(2)?,
                created_at: row.get(3)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_citations_for_item(
        &self,
        item_id: i64,
    ) -> Result<Vec<CitationEdgeRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"SELECT id, citing_item_id, cited_item_id, created_at
               FROM citation_edges
               WHERE citing_item_id = ? OR cited_item_id = ?
               ORDER BY id"#,
        )?;
        let rows = stmt.query_map(params![item_id, item_id], |row| {
            Ok(CitationEdgeRecord {
                id: row.get(0)?,
                citing_item_id: row.get(1)?,
                cited_item_id: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_citation_edge(&mut self, id: i64) -> Result<bool, StorageError> {
        let count = self
            .conn
            .execute("DELETE FROM citation_edges WHERE id = ?", params![id])?;
        Ok(count > 0)
    }

    // ------------------------------------------------------------------------
    // Attachments & CAS Blobs
    // ------------------------------------------------------------------------

    pub fn save_blob<R: std::io::Read>(
        storage_dir: &Path,
        reader: R,
    ) -> Result<(String, i64, String), StorageError> {
        save_attachment_blob(storage_dir, reader)
    }

    pub fn add_attachment(
        &mut self,
        input: &AttachmentInput,
    ) -> Result<AttachmentRecord, StorageError> {
        add_attachment(self.conn, input)
    }

    pub fn get_attachment(&self, id: i64) -> Result<Option<AttachmentRecord>, StorageError> {
        get_attachment(self.conn, id)
    }

    pub fn list_attachments(
        &self,
        document_id: i64,
    ) -> Result<Vec<AttachmentRecord>, StorageError> {
        list_attachments(self.conn, document_id)
    }

    pub fn list_attachments_by_item(
        &self,
        item_id: i64,
    ) -> Result<Vec<AttachmentRecord>, StorageError> {
        list_attachments_by_item(self.conn, item_id)
    }

    pub fn update_attachment(
        &mut self,
        att: &AttachmentRecord,
    ) -> Result<AttachmentRecord, StorageError> {
        update_attachment(self.conn, att)
    }

    pub fn delete_attachment(&mut self, id: i64) -> Result<bool, StorageError> {
        delete_attachment(self.conn, id)
    }

    pub fn delete_blob_if_unreferenced(
        &self,
        storage_dir: &Path,
        blob_path: &str,
        sha256_hex: &str,
    ) -> Result<bool, StorageError> {
        delete_blob_if_unreferenced(self.conn, storage_dir, blob_path, sha256_hex)
    }

    pub fn find_orphaned_blobs(
        &self,
        storage_dir: &Path,
    ) -> Result<Vec<OrphanedBlob>, StorageError> {
        find_orphaned_blobs(self.conn, storage_dir)
    }

    // ------------------------------------------------------------------------
    // Background Jobs
    // ------------------------------------------------------------------------

    pub fn queue_job(&mut self, input: &JobInput) -> Result<JobRecord, StorageError> {
        queue_job(self.conn, input)
    }

    pub fn insert_job(&mut self, input: &JobInput) -> Result<JobRecord, StorageError> {
        insert_job(self.conn, input)
    }

    pub fn queue_chunk_job(
        &mut self,
        item_id: i64,
        payload_json: &str,
    ) -> Result<Option<JobRecord>, StorageError> {
        queue_chunk_job(self.conn, item_id, payload_json)
    }

    pub fn acquire_next_job(
        &mut self,
        max_retries: i64,
    ) -> Result<Option<JobRecord>, StorageError> {
        acquire_next_job(self.conn, max_retries)
    }

    pub fn acquire_next_durable_job(
        &mut self,
        max_retries: i64,
    ) -> Result<Option<JobRecord>, StorageError> {
        acquire_next_durable_job(self.conn, max_retries)
    }

    pub fn acquire_job(
        &mut self,
        id: i64,
        max_retries: i64,
    ) -> Result<Option<JobRecord>, StorageError> {
        acquire_job(self.conn, id, max_retries)
    }

    pub fn complete_job(&mut self, id: i64, result_json: &str) -> Result<JobRecord, StorageError> {
        complete_job(self.conn, id, result_json)
    }

    pub fn fail_job(
        &mut self,
        id: i64,
        error_msg: &str,
        max_retries: i64,
    ) -> Result<JobRecord, StorageError> {
        fail_job(self.conn, id, error_msg, max_retries)
    }

    pub fn heartbeat_job(&mut self, id: i64) -> Result<bool, StorageError> {
        heartbeat_job(self.conn, id)
    }

    pub fn recover_stale_jobs(&mut self, max_retries: i64) -> Result<i64, StorageError> {
        recover_stale_jobs(self.conn, max_retries)
    }

    pub fn list_jobs(&self) -> Result<Vec<JobRecord>, StorageError> {
        list_jobs(self.conn)
    }

    pub fn get_job(&self, id: i64) -> Result<Option<JobRecord>, StorageError> {
        get_job(self.conn, id)
    }

    pub fn retry_job(&mut self, id: i64) -> Result<JobRecord, StorageError> {
        retry_job(self.conn, id)
    }

    pub fn delete_job(&mut self, id: i64) -> Result<bool, StorageError> {
        delete_job(self.conn, id)
    }

    // ------------------------------------------------------------------------
    // Keyset Pagination Query
    // ------------------------------------------------------------------------

    pub fn query_items(&self, query: &LibraryQuery) -> Result<LibraryPage, StorageError> {
        query_items(self.conn, query)
    }

    // ------------------------------------------------------------------------
    // File Review & Journal
    // ------------------------------------------------------------------------

    pub fn ensure_external_file(
        &mut self,
        file: &ExternalFileRecord,
    ) -> Result<ExternalFileRecord, StorageError> {
        ensure_external_file(self.conn, file)
    }

    pub fn get_external_file(&self, id: i64) -> Result<Option<ExternalFileRecord>, StorageError> {
        get_external_file(self.conn, id)
    }

    pub fn get_external_file_by_document(
        &self,
        doc_id: i64,
        role: &str,
    ) -> Result<Option<ExternalFileRecord>, StorageError> {
        get_external_file_by_document(self.conn, doc_id, role)
    }

    pub fn list_external_files(
        &self,
        item_ids: &[i64],
        limit: usize,
    ) -> Result<Vec<ExternalFileRecord>, StorageError> {
        list_external_files(self.conn, item_ids, limit)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_external_file_path(
        &mut self,
        id: i64,
        expected_version: i64,
        expected_hash: &str,
        expected_size: i64,
        path: &str,
        mtime_ns: i64,
        state: &str,
    ) -> Result<(), StorageError> {
        update_external_file_path(
            self.conn,
            id,
            expected_version,
            expected_hash,
            expected_size,
            path,
            mtime_ns,
            state,
        )
    }

    pub fn set_external_file_state(
        &mut self,
        id: i64,
        state: &str,
        current_path: Option<&str>,
    ) -> Result<(), StorageError> {
        set_external_file_state(self.conn, id, state, current_path)
    }

    pub fn insert_filename_proposal(
        &mut self,
        proposal: &FilenameProposalRecord,
    ) -> Result<FilenameProposalRecord, StorageError> {
        insert_filename_proposal(self.conn, proposal)
    }

    pub fn get_filename_proposal(
        &self,
        id: i64,
    ) -> Result<Option<FilenameProposalRecord>, StorageError> {
        get_filename_proposal(self.conn, id)
    }

    pub fn list_filename_proposals(
        &self,
        item_ids: &[i64],
        limit: usize,
    ) -> Result<Vec<FilenameProposalRecord>, StorageError> {
        list_filename_proposals(self.conn, item_ids, limit)
    }

    pub fn set_filename_proposal_status(
        &mut self,
        id: i64,
        status: &str,
        message: &str,
    ) -> Result<(), StorageError> {
        set_filename_proposal_status(self.conn, id, status, message)
    }

    pub fn ensure_duplicate_review(
        &mut self,
        review: DuplicateReviewRecord,
    ) -> Result<DuplicateReviewRecord, StorageError> {
        ensure_duplicate_review(self.conn, review)
    }

    pub fn get_duplicate_review(
        &self,
        id: i64,
    ) -> Result<Option<DuplicateReviewRecord>, StorageError> {
        get_duplicate_review(self.conn, id)
    }

    pub fn get_duplicate_review_by_pair(
        &self,
        left: i64,
        right: i64,
    ) -> Result<Option<DuplicateReviewRecord>, StorageError> {
        get_duplicate_review_by_pair(self.conn, left, right)
    }

    pub fn list_duplicate_reviews(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<DuplicateReviewRecord>, StorageError> {
        list_duplicate_reviews(self.conn, status, limit)
    }

    pub fn set_duplicate_review_resolution(
        &mut self,
        id: i64,
        status: &str,
        decision: &str,
        left_version: i64,
        right_version: i64,
    ) -> Result<(), StorageError> {
        set_duplicate_review_resolution(
            self.conn,
            id,
            status,
            decision,
            left_version,
            right_version,
        )
    }

    pub fn insert_file_operation_journal(
        &mut self,
        op: &FileOperationJournalRecord,
    ) -> Result<FileOperationJournalRecord, StorageError> {
        insert_file_operation_journal(self.conn, op)
    }

    pub fn get_file_operation_journal(
        &self,
        id: i64,
    ) -> Result<Option<FileOperationJournalRecord>, StorageError> {
        get_file_operation_journal(self.conn, id)
    }

    pub fn update_file_operation_journal(
        &mut self,
        id: i64,
        phase: &str,
        error: Option<&str>,
    ) -> Result<(), StorageError> {
        update_file_operation_journal(self.conn, id, phase, error)
    }

    pub fn list_file_operation_journals(
        &self,
        operation_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<FileOperationJournalRecord>, StorageError> {
        list_file_operation_journals(self.conn, operation_id, limit)
    }

    // ------------------------------------------------------------------------
    // Saved Searches
    // ------------------------------------------------------------------------

    pub fn create_saved_search(
        &mut self,
        name: &str,
        query_json: &str,
    ) -> Result<SavedSearchRecord, StorageError> {
        create_saved_search(self.conn, name, query_json)
    }

    pub fn get_saved_search(&self, id: i64) -> Result<Option<SavedSearchRecord>, StorageError> {
        get_saved_search(self.conn, id)
    }

    pub fn list_saved_searches(&self) -> Result<Vec<SavedSearchRecord>, StorageError> {
        list_saved_searches(self.conn)
    }

    pub fn delete_saved_search(&mut self, id: i64) -> Result<bool, StorageError> {
        delete_saved_search(self.conn, id)
    }

    // ------------------------------------------------------------------------
    // Enrichment Runs
    // ------------------------------------------------------------------------

    pub fn insert_enrichment_run(
        &mut self,
        run: &EnrichmentRunRecord,
    ) -> Result<EnrichmentRunRecord, StorageError> {
        insert_enrichment_run(self.conn, run)
    }

    pub fn get_enrichment_run(&self, id: i64) -> Result<Option<EnrichmentRunRecord>, StorageError> {
        get_enrichment_run(self.conn, id)
    }

    pub fn list_enrichment_runs_for_item(
        &self,
        item_id: i64,
        limit: usize,
    ) -> Result<Vec<EnrichmentRunRecord>, StorageError> {
        list_enrichment_runs_for_item(self.conn, item_id, limit)
    }

    pub fn apply_enrichment_atomic(
        &mut self,
        item: &LibraryItemRecord,
        tags: &[String],
        expected_version: i64,
        run_id: i64,
        applied_json: &str,
    ) -> Result<(LibraryItemRecord, EnrichmentRunRecord), StorageError> {
        apply_enrichment_atomic(
            self.conn,
            item,
            tags,
            expected_version,
            run_id,
            applied_json,
        )
    }

    // ------------------------------------------------------------------------
    // Staged Ingest & Processing
    // ------------------------------------------------------------------------

    pub fn persist_ingest(
        &mut self,
        in_: &PersistIngestInput,
    ) -> Result<PersistIngestResult, StorageError> {
        persist_ingest(self.conn, in_)
    }

    pub fn persist_analysis(
        &mut self,
        in_: &PersistAnalysisInput,
    ) -> Result<PersistIngestResult, StorageError> {
        persist_analysis(self.conn, in_)
    }

    pub fn persist_chunks(
        &mut self,
        in_: &PersistChunksInput,
    ) -> Result<RevisionRecord, StorageError> {
        persist_chunks(self.conn, in_)
    }

    pub fn persist_attachment(
        &mut self,
        in_: &PersistAttachmentInput,
    ) -> Result<PersistAttachmentResult, StorageError> {
        persist_attachment(self.conn, in_)
    }

    pub fn get_processing_state(
        &self,
        item_id: i64,
    ) -> Result<Option<ProcessingStateRecord>, StorageError> {
        get_processing_state(self.conn, item_id)
    }

    pub fn list_processing_states(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ProcessingStateRecord>, StorageError> {
        list_processing_states(self.conn, status, limit)
    }

    pub fn set_chunk_status(
        &mut self,
        item_id: i64,
        status: &str,
        chunk_error: Option<&str>,
    ) -> Result<(), StorageError> {
        set_chunk_status(self.conn, item_id, status, chunk_error)
    }

    // ------------------------------------------------------------------------
    // Purge
    // ------------------------------------------------------------------------

    pub fn purge_all(&mut self) -> Result<PurgeResult, StorageError> {
        purge_all(self.conn)
    }

    // ------------------------------------------------------------------------
    // FTS5 BM25 Search
    // ------------------------------------------------------------------------

    pub fn search_items_bm25(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>, StorageError> {
        search_items_bm25_conn(self.conn, query, limit)
    }

    pub fn search_chunks_bm25(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChunkSearchResult>, StorageError> {
        search_chunks_bm25_conn(self.conn, query, limit)
    }
}

/// Read-only repository for concurrent searching and item lookups without mutability.
pub struct StorageReader<'a> {
    conn: &'a Connection,
}

impl<'a> StorageReader<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn get_document(&self, id: i64) -> Result<Option<DocumentRecord>, StorageError> {
        let sql = format!("SELECT {} FROM documents WHERE id = ?", DOCUMENT_SELECT);
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_document_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_document_by_sha256(
        &self,
        sha256: &str,
    ) -> Result<Option<DocumentRecord>, StorageError> {
        validate_sha256(sha256)?;
        let sql = format!("SELECT {} FROM documents WHERE sha256 = ?", DOCUMENT_SELECT);
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![sha256])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_document_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn list_documents(
        &self,
        include_archived: bool,
    ) -> Result<Vec<DocumentRecord>, StorageError> {
        let sql = if include_archived {
            format!("SELECT {} FROM documents ORDER BY id", DOCUMENT_SELECT)
        } else {
            format!(
                "SELECT {} FROM documents WHERE archived = 0 ORDER BY id",
                DOCUMENT_SELECT
            )
        };
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], map_document_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_metadata(&self, doc_id: i64) -> Result<Option<CanonicalMetadata>, StorageError> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT canonical_json FROM metadata WHERE document_id = ?",
                params![doc_id],
                |row| row.get(0),
            )
            .ok();

        if let Some(json_str) = raw {
            let meta: CanonicalMetadata = serde_json::from_str(&json_str)?;
            Ok(Some(meta))
        } else {
            Ok(None)
        }
    }

    pub fn get_revision(&self, id: i64) -> Result<Option<RevisionRecord>, StorageError> {
        let sql = format!("SELECT {} FROM revisions WHERE id = ?", REVISION_SELECT);
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_revision_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_active_revision(&self, doc_id: i64) -> Result<Option<RevisionRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM revisions WHERE document_id = ? AND active = 1 LIMIT 1",
            REVISION_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![doc_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_revision_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn list_revisions(&self, doc_id: i64) -> Result<Vec<RevisionRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM revisions WHERE document_id = ? ORDER BY id",
            REVISION_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![doc_id], map_revision_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_chunk(&self, id: i64) -> Result<Option<ChunkRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, revision_id, ordinal, text, section, kind FROM chunks WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(ChunkRecord {
                id: row.get(0)?,
                revision_id: row.get(1)?,
                ordinal: row.get(2)?,
                text: row.get(3)?,
                section: row.get(4)?,
                kind: row.get(5)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_chunks(&self, revision_id: i64) -> Result<Vec<ChunkRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, revision_id, ordinal, text, section, kind FROM chunks WHERE revision_id = ? ORDER BY ordinal",
        )?;
        let rows = stmt.query_map(params![revision_id], |row| {
            Ok(ChunkRecord {
                id: row.get(0)?,
                revision_id: row.get(1)?,
                ordinal: row.get(2)?,
                text: row.get(3)?,
                section: row.get(4)?,
                kind: row.get(5)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_library_item_by_id(
        &self,
        item_id: i64,
    ) -> Result<Option<LibraryItemRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM library_items WHERE id = ?",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![item_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_library_item_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_library_item_by_sha256(
        &self,
        sha256: &str,
    ) -> Result<Option<LibraryItemRecord>, StorageError> {
        validate_sha256(sha256)?;
        let sql = format!(
            "SELECT {} FROM library_items WHERE sha256 = ? LIMIT 1",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![sha256])?;
        if let Some(row) = rows.next()? {
            Ok(Some(map_library_item_row(row)?))
        } else {
            Ok(None)
        }
    }

    pub fn list_library_items(&self) -> Result<Vec<LibraryItemRecord>, StorageError> {
        let sql = format!(
            "SELECT {} FROM library_items ORDER BY id",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], map_library_item_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_library_items_page(
        &self,
        after_id: i64,
        limit: usize,
    ) -> Result<LibraryPage, StorageError> {
        let q = LibraryQuery {
            limit,
            sort: crate::models::SortField::Id,
            order: crate::models::SortOrder::Asc,
            cursor: if after_id > 0 {
                Some(crate::models::LibraryQueryCursor {
                    string_value: None,
                    int_value: Some(after_id),
                    year_null: false,
                    id: after_id,
                })
            } else {
                None
            },
            ..Default::default()
        };
        self.query_items(&q)
    }

    pub fn list_library_items_offset(
        &self,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<LibraryItemRecord>, StorageError> {
        let lim = if limit == 0 || limit > 500 { 50 } else { limit };
        let sql = format!(
            "SELECT {} FROM library_items ORDER BY id LIMIT ? OFFSET ?",
            LIBRARY_ITEM_SELECT
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![lim as i64, offset as i64], map_library_item_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_item_count(&self) -> Result<i64, StorageError> {
        self.count_library_items()
    }

    pub fn count_library_items(&self) -> Result<i64, StorageError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM library_items", [], |row| row.get(0))?;
        Ok(count)
    }

    pub fn find_duplicate_pairs(
        &self,
        limit: usize,
    ) -> Result<Vec<DuplicatePairRecord>, StorageError> {
        let lim = if limit == 0 || limit > 10000 {
            1000
        } else {
            limit
        };
        let sql = r#"WITH pairs AS (
            SELECT a.id AS a_id, b.id AS b_id, 'doi' AS reason
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.doi IS NOT NULL AND a.doi <> '' AND LOWER(a.doi) = LOWER(b.doi)
            UNION ALL
            SELECT a.id, b.id, 'isbn'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.isbn IS NOT NULL AND a.isbn <> '' AND LOWER(a.isbn) = LOWER(b.isbn)
            UNION ALL
            SELECT a.id, b.id, 'pmid'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.pmid IS NOT NULL AND a.pmid <> '' AND a.pmid = b.pmid
            UNION ALL
            SELECT a.id, b.id, 'arxiv'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.arxiv_id IS NOT NULL AND a.arxiv_id <> '' AND LOWER(a.arxiv_id) = LOWER(b.arxiv_id)
            UNION ALL
            SELECT a.id, b.id, 'pmcid'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.pmcid IS NOT NULL AND a.pmcid <> '' AND a.pmcid = b.pmcid
            UNION ALL
            SELECT a.id, b.id, 'title_year'
            FROM library_items a JOIN library_items b ON a.id < b.id AND a.year IS NOT NULL AND a.year = b.year AND a.title <> '' AND a.title = b.title COLLATE NOCASE
        )
        SELECT a_id, b_id, MIN(reason) FROM pairs GROUP BY a_id, b_id ORDER BY a_id, b_id LIMIT ?"#;

        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![lim as i64], |row| {
            Ok(DuplicatePairRecord {
                item_a_id: row.get(0)?,
                item_b_id: row.get(1)?,
                reason: row.get(2)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_collection(&self, id: i64) -> Result<Option<CollectionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, parent_id, created_at FROM collections WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(CollectionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                parent_id: row.get(3)?,
                created_at: row.get(4)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_collections(&self) -> Result<Vec<CollectionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, parent_id, created_at FROM collections ORDER BY id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(CollectionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                parent_id: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_item_collections(
        &self,
        item_id: i64,
    ) -> Result<Vec<CollectionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"SELECT c.id, c.name, c.description, c.parent_id, c.created_at
               FROM collections c JOIN item_collections ic ON c.id = ic.collection_id
               WHERE ic.item_id = ? ORDER BY c.id"#,
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(CollectionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                parent_id: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_item_collection_ids(&self, item_id: i64) -> Result<Vec<i64>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT collection_id FROM item_collections WHERE item_id = ? ORDER BY collection_id",
        )?;
        let rows = stmt.query_map(params![item_id], |row| row.get(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_tag_by_name(&self, name: &str) -> Result<Option<TagRecord>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_at FROM tags WHERE name = ?")?;
        let mut rows = stmt.query(params![name.trim()])?;
        if let Some(row) = rows.next()? {
            Ok(Some(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn get_tag(&self, id: i64) -> Result<Option<TagRecord>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_at FROM tags WHERE id = ?")?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_tags(&self) -> Result<Vec<TagRecord>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, created_at FROM tags ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_item_tags(&self, item_id: i64) -> Result<Vec<TagRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"SELECT t.id, t.name, t.created_at
               FROM tags t JOIN item_tags it ON t.id = it.tag_id
               WHERE it.item_id = ? ORDER BY t.id"#,
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(TagRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_note(&self, id: i64) -> Result<Option<NoteRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, content, created_at, updated_at FROM notes WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(NoteRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                content: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_notes_for_item(&self, item_id: i64) -> Result<Vec<NoteRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, content, created_at, updated_at FROM notes WHERE item_id = ? ORDER BY id",
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(NoteRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                content: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_annotation(&self, id: i64) -> Result<Option<AnnotationRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, page, highlight, comment, bbox_json, created_at FROM annotations WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(AnnotationRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                page: row.get(2)?,
                highlight: row.get(3)?,
                comment: row.get(4)?,
                bbox_json: row.get(5)?,
                created_at: row.get(6)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_annotations_for_item(
        &self,
        item_id: i64,
    ) -> Result<Vec<AnnotationRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, page, highlight, comment, bbox_json, created_at FROM annotations WHERE item_id = ? ORDER BY id",
        )?;
        let rows = stmt.query_map(params![item_id], |row| {
            Ok(AnnotationRecord {
                id: row.get(0)?,
                item_id: row.get(1)?,
                page: row.get(2)?,
                highlight: row.get(3)?,
                comment: row.get(4)?,
                bbox_json: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_citation_edge(&self, id: i64) -> Result<Option<CitationEdgeRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, citing_item_id, cited_item_id, created_at FROM citation_edges WHERE id = ?",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(CitationEdgeRecord {
                id: row.get(0)?,
                citing_item_id: row.get(1)?,
                cited_item_id: row.get(2)?,
                created_at: row.get(3)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn list_citations_for_item(
        &self,
        item_id: i64,
    ) -> Result<Vec<CitationEdgeRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"SELECT id, citing_item_id, cited_item_id, created_at
               FROM citation_edges
               WHERE citing_item_id = ? OR cited_item_id = ?
               ORDER BY id"#,
        )?;
        let rows = stmt.query_map(params![item_id, item_id], |row| {
            Ok(CitationEdgeRecord {
                id: row.get(0)?,
                citing_item_id: row.get(1)?,
                cited_item_id: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_attachment(&self, id: i64) -> Result<Option<AttachmentRecord>, StorageError> {
        get_attachment(self.conn, id)
    }

    pub fn list_attachments(
        &self,
        document_id: i64,
    ) -> Result<Vec<AttachmentRecord>, StorageError> {
        list_attachments(self.conn, document_id)
    }

    pub fn list_attachments_by_item(
        &self,
        item_id: i64,
    ) -> Result<Vec<AttachmentRecord>, StorageError> {
        list_attachments_by_item(self.conn, item_id)
    }

    pub fn find_orphaned_blobs(
        &self,
        storage_dir: &Path,
    ) -> Result<Vec<OrphanedBlob>, StorageError> {
        find_orphaned_blobs(self.conn, storage_dir)
    }

    pub fn list_jobs(&self) -> Result<Vec<JobRecord>, StorageError> {
        list_jobs(self.conn)
    }

    pub fn get_job(&self, id: i64) -> Result<Option<JobRecord>, StorageError> {
        get_job(self.conn, id)
    }

    pub fn query_items(&self, query: &LibraryQuery) -> Result<LibraryPage, StorageError> {
        query_items(self.conn, query)
    }

    pub fn get_external_file(&self, id: i64) -> Result<Option<ExternalFileRecord>, StorageError> {
        get_external_file(self.conn, id)
    }

    pub fn get_external_file_by_document(
        &self,
        doc_id: i64,
        role: &str,
    ) -> Result<Option<ExternalFileRecord>, StorageError> {
        get_external_file_by_document(self.conn, doc_id, role)
    }

    pub fn list_external_files(
        &self,
        item_ids: &[i64],
        limit: usize,
    ) -> Result<Vec<ExternalFileRecord>, StorageError> {
        list_external_files(self.conn, item_ids, limit)
    }

    pub fn get_filename_proposal(
        &self,
        id: i64,
    ) -> Result<Option<FilenameProposalRecord>, StorageError> {
        get_filename_proposal(self.conn, id)
    }

    pub fn list_filename_proposals(
        &self,
        item_ids: &[i64],
        limit: usize,
    ) -> Result<Vec<FilenameProposalRecord>, StorageError> {
        list_filename_proposals(self.conn, item_ids, limit)
    }

    pub fn get_duplicate_review(
        &self,
        id: i64,
    ) -> Result<Option<DuplicateReviewRecord>, StorageError> {
        get_duplicate_review(self.conn, id)
    }

    pub fn get_duplicate_review_by_pair(
        &self,
        left: i64,
        right: i64,
    ) -> Result<Option<DuplicateReviewRecord>, StorageError> {
        get_duplicate_review_by_pair(self.conn, left, right)
    }

    pub fn list_duplicate_reviews(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<DuplicateReviewRecord>, StorageError> {
        list_duplicate_reviews(self.conn, status, limit)
    }

    pub fn get_file_operation_journal(
        &self,
        id: i64,
    ) -> Result<Option<FileOperationJournalRecord>, StorageError> {
        get_file_operation_journal(self.conn, id)
    }

    pub fn list_file_operation_journals(
        &self,
        operation_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<FileOperationJournalRecord>, StorageError> {
        list_file_operation_journals(self.conn, operation_id, limit)
    }

    pub fn get_saved_search(&self, id: i64) -> Result<Option<SavedSearchRecord>, StorageError> {
        get_saved_search(self.conn, id)
    }

    pub fn list_saved_searches(&self) -> Result<Vec<SavedSearchRecord>, StorageError> {
        list_saved_searches(self.conn)
    }

    pub fn get_enrichment_run(&self, id: i64) -> Result<Option<EnrichmentRunRecord>, StorageError> {
        get_enrichment_run(self.conn, id)
    }

    pub fn list_enrichment_runs_for_item(
        &self,
        item_id: i64,
        limit: usize,
    ) -> Result<Vec<EnrichmentRunRecord>, StorageError> {
        list_enrichment_runs_for_item(self.conn, item_id, limit)
    }

    pub fn get_processing_state(
        &self,
        item_id: i64,
    ) -> Result<Option<ProcessingStateRecord>, StorageError> {
        get_processing_state(self.conn, item_id)
    }

    pub fn list_processing_states(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ProcessingStateRecord>, StorageError> {
        list_processing_states(self.conn, status, limit)
    }

    pub fn search_items_bm25(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>, StorageError> {
        search_items_bm25_conn(self.conn, query, limit)
    }

    pub fn search_chunks_bm25(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChunkSearchResult>, StorageError> {
        search_chunks_bm25_conn(self.conn, query, limit)
    }
}

// ----------------------------------------------------------------------------
// FTS5 BM25 Internal Helpers
// ----------------------------------------------------------------------------

fn search_items_bm25_conn(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<SearchResult>, StorageError> {
    let clean_query = sanitize_fts_query(query);
    if clean_query.is_empty() {
        return Ok(Vec::new());
    }

    let lim = if limit == 0 { 20 } else { limit };

    let mut stmt = conn.prepare(
        r#"SELECT li.id, li.title, COALESCE(li.authors_json, ''),
                  snippet(items_fts, 2, '<b>', '</b>', '...', 20),
                  bm25(items_fts) as rank
           FROM items_fts
           JOIN library_items li ON li.id = items_fts.rowid
           WHERE items_fts MATCH ?
           ORDER BY rank ASC
           LIMIT ?"#,
    )?;

    let rows = stmt.query_map(params![clean_query, lim as i64], |row| {
        let item_id: i64 = row.get(0)?;
        let title: String = row.get(1)?;
        let authors_json: String = row.get(2)?;
        let snippet: Option<String> = row.get(3)?;
        let score: f64 = row.get(4)?;

        let authors = if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&authors_json) {
            parsed.join(", ")
        } else {
            authors_json
        };

        Ok(SearchResult {
            item_id,
            title,
            authors,
            snippet,
            score,
        })
    })?;

    let mut results = Vec::new();
    for r in rows {
        results.push(r?);
    }
    Ok(results)
}

fn search_chunks_bm25_conn(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<ChunkSearchResult>, StorageError> {
    let clean_query = sanitize_fts_query(query);
    if clean_query.is_empty() {
        return Ok(Vec::new());
    }

    let lim = if limit == 0 { 20 } else { limit };

    let mut stmt = conn.prepare(
        r#"SELECT c.id, c.revision_id, r.document_id, c.section,
                  snippet(chunks_fts, 0, '<b>', '</b>', '...', 25),
                  bm25(chunks_fts) as rank
           FROM chunks_fts
           JOIN chunks c ON c.id = chunks_fts.rowid
           JOIN revisions r ON r.id = c.revision_id
           WHERE chunks_fts MATCH ? AND r.active = 1
           ORDER BY rank ASC
           LIMIT ?"#,
    )?;

    let rows = stmt.query_map(params![clean_query, lim as i64], |row| {
        Ok(ChunkSearchResult {
            chunk_id: row.get(0)?,
            revision_id: row.get(1)?,
            document_id: row.get(2)?,
            section: row.get(3)?,
            snippet: row.get(4)?,
            score: row.get(5)?,
        })
    })?;

    let mut results = Vec::new();
    for r in rows {
        results.push(r?);
    }
    Ok(results)
}

fn sanitize_fts_query(raw: &str) -> String {
    let words: Vec<&str> = raw
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();

    if words.is_empty() {
        return String::new();
    }

    words
        .into_iter()
        .map(|w| format!("\"{}\"", w))
        .collect::<Vec<String>>()
        .join(" ")
}
