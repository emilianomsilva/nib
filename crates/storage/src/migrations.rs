use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

use crate::error::StorageError;

pub struct Migration {
    pub version: usize,
    pub description: &'static str,
    pub ddl: &'static str,
}

fn compute_checksum(sql: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(sql.as_bytes());
    let hash = hasher.finalize();
    hash.iter().map(|b| format!("{:02x}", b)).collect()
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        description: "rust_v1_core_documents_metadata_revisions_chunks_attachments",
        ddl: r#"CREATE TABLE documents (
            id INTEGER PRIMARY KEY,
            sha256 TEXT NOT NULL UNIQUE CHECK(length(sha256) = 64),
            original_path TEXT NOT NULL,
            current_path TEXT NOT NULL,
            archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0, 1))
        );
        CREATE TABLE metadata (
            document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
            canonical_json TEXT NOT NULL,
            schema_version INTEGER NOT NULL,
            provenance_json TEXT NOT NULL DEFAULT '{}',
            title TEXT NOT NULL DEFAULT '',
            authors TEXT NOT NULL DEFAULT '',
            topics TEXT NOT NULL DEFAULT '',
            identifiers TEXT NOT NULL DEFAULT '',
            abstract_text TEXT NOT NULL DEFAULT '',
            searchable_text TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE attachments (
            id INTEGER PRIMARY KEY,
            document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
            path TEXT NOT NULL,
            mime_type TEXT,
            size INTEGER NOT NULL,
            sha256 TEXT NOT NULL
        );
        CREATE TABLE revisions (
            id INTEGER PRIMARY KEY,
            document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
            extractor_version TEXT NOT NULL,
            source_hash TEXT NOT NULL,
            active INTEGER NOT NULL DEFAULT 0 CHECK(active IN (0, 1)),
            UNIQUE(document_id, extractor_version, source_hash)
        );
        CREATE UNIQUE INDEX one_active_revision ON revisions(document_id) WHERE active = 1;
        CREATE TABLE chunks (
            id INTEGER PRIMARY KEY,
            revision_id INTEGER NOT NULL REFERENCES revisions(id) ON DELETE CASCADE,
            ordinal INTEGER NOT NULL,
            text TEXT NOT NULL,
            section TEXT,
            kind TEXT NOT NULL,
            UNIQUE(revision_id, ordinal)
        );"#,
    },
    Migration {
        version: 2,
        description: "rust_v2_library_collections_tags_notes_annotations_citations_jobs",
        ddl: r#"CREATE TABLE IF NOT EXISTS library_items (
            id INTEGER PRIMARY KEY,
            sha256 TEXT REFERENCES documents(sha256) ON DELETE CASCADE,
            document_type TEXT NOT NULL,
            title TEXT NOT NULL,
            authors_json TEXT,
            year INTEGER,
            doi TEXT,
            isbn TEXT,
            arxiv_id TEXT,
            pmid TEXT,
            pmcid TEXT,
            abstract_text TEXT,
            journal TEXT,
            volume TEXT,
            issue TEXT,
            pages TEXT,
            publisher TEXT,
            url TEXT,
            starred INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS collections (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT,
            parent_id INTEGER REFERENCES collections(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS item_collections (
            item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (item_id, collection_id)
        );
        CREATE TABLE IF NOT EXISTS tags (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS item_tags (
            item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (item_id, tag_id)
        );
        CREATE TABLE IF NOT EXISTS notes (
            id INTEGER PRIMARY KEY,
            item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            content TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS annotations (
            id INTEGER PRIMARY KEY,
            item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            page INTEGER,
            highlight TEXT,
            comment TEXT,
            bbox_json TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE TABLE IF NOT EXISTS citation_edges (
            id INTEGER PRIMARY KEY,
            citing_item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            cited_item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(citing_item_id, cited_item_id)
        );
        CREATE TABLE IF NOT EXISTS jobs (
            id INTEGER PRIMARY KEY,
            item_id INTEGER REFERENCES library_items(id) ON DELETE CASCADE,
            kind TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            payload_json TEXT,
            result_json TEXT,
            error TEXT,
            attempts INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );"#,
    },
    Migration {
        version: 3,
        description: "rust_v3_attachments_item_id_blob_path",
        ddl: r#"ALTER TABLE attachments ADD COLUMN item_id INTEGER REFERENCES library_items(id) ON DELETE CASCADE;
        ALTER TABLE attachments ADD COLUMN blob_path TEXT;"#,
    },
    Migration {
        version: 4,
        description: "rust_v4_library_items_tags_column",
        ddl: r#"ALTER TABLE library_items ADD COLUMN tags TEXT NOT NULL DEFAULT '';"#,
    },
    Migration {
        version: 5,
        description: "go_v5_fts5_tables_triggers_backfill",
        ddl: r#"CREATE VIRTUAL TABLE IF NOT EXISTS items_fts USING fts5(
            title, authors_json, abstract_text, journal, tags,
            content='library_items', content_rowid='id'
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
            text, section,
            content='chunks', content_rowid='id'
        );
        CREATE TRIGGER IF NOT EXISTS items_fts_insert AFTER INSERT ON library_items BEGIN
          INSERT INTO items_fts(rowid, title, authors_json, abstract_text, journal, tags)
          VALUES (new.id, new.title, new.authors_json, new.abstract_text, new.journal, new.tags);
        END;
        CREATE TRIGGER IF NOT EXISTS items_fts_delete AFTER DELETE ON library_items BEGIN
          INSERT INTO items_fts(items_fts, rowid, title, authors_json, abstract_text, journal, tags)
          VALUES ('delete', old.id, old.title, old.authors_json, old.abstract_text, old.journal, old.tags);
        END;
        CREATE TRIGGER IF NOT EXISTS items_fts_update AFTER UPDATE ON library_items BEGIN
          INSERT INTO items_fts(items_fts, rowid, title, authors_json, abstract_text, journal, tags)
          VALUES ('delete', old.id, old.title, old.authors_json, old.abstract_text, old.journal, old.tags);
          INSERT INTO items_fts(rowid, title, authors_json, abstract_text, journal, tags)
          VALUES (new.id, new.title, new.authors_json, new.abstract_text, new.journal, new.tags);
        END;
        CREATE TRIGGER IF NOT EXISTS item_tags_fts_insert AFTER INSERT ON item_tags BEGIN
          UPDATE library_items
          SET tags = (
            SELECT GROUP_CONCAT(t.name, ',')
            FROM item_tags it
            JOIN tags t ON t.id = it.tag_id
            WHERE it.item_id = new.item_id
          )
          WHERE id = new.item_id;
        END;
        CREATE TRIGGER IF NOT EXISTS item_tags_fts_delete AFTER DELETE ON item_tags BEGIN
          UPDATE library_items
          SET tags = COALESCE((
            SELECT GROUP_CONCAT(t.name, ',')
            FROM item_tags it
            JOIN tags t ON t.id = it.tag_id
            WHERE it.item_id = old.item_id
          ), '')
          WHERE id = old.item_id;
        END;
        CREATE TRIGGER IF NOT EXISTS chunks_fts_insert AFTER INSERT ON chunks BEGIN
          INSERT INTO chunks_fts(rowid, text, section)
          VALUES (new.id, new.text, new.section);
        END;
        CREATE TRIGGER IF NOT EXISTS chunks_fts_delete AFTER DELETE ON chunks BEGIN
          INSERT INTO chunks_fts(chunks_fts, rowid, text, section)
          VALUES ('delete', old.id, old.text, old.section);
        END;
        CREATE TRIGGER IF NOT EXISTS chunks_fts_update AFTER UPDATE ON chunks BEGIN
          INSERT INTO chunks_fts(chunks_fts, rowid, text, section)
          VALUES ('delete', old.id, old.text, old.section);
          INSERT INTO chunks_fts(rowid, text, section)
          VALUES (new.id, new.text, new.section);
        END;
        INSERT INTO items_fts(items_fts) VALUES ('rebuild');
        INSERT INTO chunks_fts(chunks_fts) VALUES ('rebuild');"#,
    },
    Migration {
        version: 6,
        description: "go_v6_performance_provenance_jobs_saved_searches",
        ddl: r#"ALTER TABLE library_items ADD COLUMN version INTEGER NOT NULL DEFAULT 1;
        ALTER TABLE library_items ADD COLUMN canonical_json TEXT;
        ALTER TABLE library_items ADD COLUMN provenance_json TEXT NOT NULL DEFAULT '{}';
        ALTER TABLE library_items ADD COLUMN field_locks_json TEXT NOT NULL DEFAULT '{}';
        ALTER TABLE jobs ADD COLUMN priority INTEGER NOT NULL DEFAULT 0;
        ALTER TABLE jobs ADD COLUMN not_before TEXT;
        CREATE INDEX IF NOT EXISTS idx_library_items_sha256 ON library_items(sha256);
        CREATE INDEX IF NOT EXISTS idx_library_items_doi ON library_items(doi);
        CREATE INDEX IF NOT EXISTS idx_library_items_isbn ON library_items(isbn);
        CREATE INDEX IF NOT EXISTS idx_library_items_pmid ON library_items(pmid);
        CREATE INDEX IF NOT EXISTS idx_library_items_arxiv ON library_items(arxiv_id);
        CREATE INDEX IF NOT EXISTS idx_library_items_updated ON library_items(updated_at, id);
        CREATE INDEX IF NOT EXISTS idx_item_tags_item ON item_tags(item_id);
        CREATE INDEX IF NOT EXISTS idx_item_collections_item ON item_collections(item_id);
        CREATE INDEX IF NOT EXISTS idx_attachments_item ON attachments(item_id);
        CREATE INDEX IF NOT EXISTS idx_attachments_document ON attachments(document_id);
        CREATE INDEX IF NOT EXISTS idx_jobs_dispatch ON jobs(status, priority DESC, id ASC);
        CREATE TABLE IF NOT EXISTS enrichment_runs (
            id INTEGER PRIMARY KEY,
            item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            provider TEXT NOT NULL,
            mode TEXT NOT NULL,
            status TEXT NOT NULL,
            before_json TEXT NOT NULL,
            candidate_json TEXT NOT NULL,
            report_json TEXT NOT NULL,
            applied_json TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            applied_at TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_enrichment_runs_item ON enrichment_runs(item_id, id DESC);
        CREATE TABLE IF NOT EXISTS saved_searches (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            query_json TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );"#,
    },
    Migration {
        version: 7,
        description: "go_v7_large_library_indexes",
        ddl: r#"CREATE INDEX IF NOT EXISTS idx_library_items_pmcid ON library_items(pmcid);
        CREATE INDEX IF NOT EXISTS idx_library_items_title_year ON library_items(title COLLATE NOCASE, year, id);
        CREATE INDEX IF NOT EXISTS idx_jobs_ready ON jobs(status, not_before, priority DESC, id ASC);
        CREATE INDEX IF NOT EXISTS idx_enrichment_runs_status ON enrichment_runs(item_id, status, id DESC);"#,
    },
    Migration {
        version: 8,
        description: "go_v8_durable_job_leases",
        ddl: r#"ALTER TABLE jobs ADD COLUMN lease_until TEXT;
        ALTER TABLE jobs ADD COLUMN heartbeat_at TEXT;
        CREATE INDEX IF NOT EXISTS idx_jobs_lease ON jobs(status, lease_until, id);"#,
    },
    Migration {
        version: 9,
        description: "go_v9_staged_document_processing",
        ddl: r#"CREATE TABLE IF NOT EXISTS document_processing (
            document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
            item_id INTEGER NOT NULL UNIQUE REFERENCES library_items(id) ON DELETE CASCADE,
            metadata_status TEXT NOT NULL DEFAULT 'ready',
            chunk_status TEXT NOT NULL DEFAULT 'pending',
            chunk_error TEXT,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_document_processing_chunk_status ON document_processing(chunk_status, updated_at);
        INSERT OR IGNORE INTO document_processing(document_id,item_id,metadata_status,chunk_status)
        SELECT d.id,li.id,'ready',CASE WHEN EXISTS(
            SELECT 1 FROM revisions r JOIN chunks c ON c.revision_id=r.id
            WHERE r.document_id=d.id AND r.active=1
        ) THEN 'chunked' ELSE 'pending' END
        FROM documents d JOIN library_items li ON li.sha256=d.sha256;"#,
    },
    Migration {
        version: 10,
        description: "go_v10_external_files_review_journals",
        ddl: r#"CREATE TABLE IF NOT EXISTS external_files (
            id INTEGER PRIMARY KEY,
            document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
            role TEXT NOT NULL DEFAULT 'document_source' CHECK(role IN ('document_source','attachment')),
            original_path TEXT NOT NULL,
            current_path TEXT NOT NULL,
            sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
            size INTEGER NOT NULL CHECK(size >= 0),
            mtime_ns INTEGER NOT NULL DEFAULT 0,
            path_version INTEGER NOT NULL DEFAULT 1,
            state TEXT NOT NULL DEFAULT 'active' CHECK(state IN ('active','missing','modified','trashed')),
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(document_id, role)
        );
        CREATE INDEX IF NOT EXISTS idx_external_files_state ON external_files(state, updated_at);
        CREATE INDEX IF NOT EXISTS idx_external_files_path ON external_files(current_path);
        CREATE TABLE IF NOT EXISTS filename_proposals (
            id INTEGER PRIMARY KEY,
            external_file_id INTEGER NOT NULL REFERENCES external_files(id) ON DELETE CASCADE,
            item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            current_path TEXT NOT NULL,
            proposed_name TEXT NOT NULL,
            proposed_path TEXT NOT NULL,
            metadata_fingerprint TEXT NOT NULL,
            expected_sha256 TEXT NOT NULL,
            expected_size INTEGER NOT NULL,
            expected_path_version INTEGER NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','applied','rejected','conflict')),
            reason TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            applied_at TEXT,
            error TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_filename_proposals_status ON filename_proposals(status, created_at);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_filename_proposals_pending ON filename_proposals(external_file_id, current_path, proposed_path, metadata_fingerprint) WHERE status='pending';
        CREATE TABLE IF NOT EXISTS duplicate_reviews (
            id INTEGER PRIMARY KEY,
            left_item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            right_item_id INTEGER NOT NULL REFERENCES library_items(id) ON DELETE CASCADE,
            left_version INTEGER NOT NULL,
            right_version INTEGER NOT NULL,
            left_sha256 TEXT,
            right_sha256 TEXT,
            match_reason TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','resolved','conflict')),
            decision TEXT CHECK(decision IN ('keep_left','keep_right','keep_both')),
            resolution_json TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(left_item_id, right_item_id),
            CHECK(left_item_id < right_item_id)
        );
        CREATE INDEX IF NOT EXISTS idx_duplicate_reviews_status ON duplicate_reviews(status, updated_at);
        CREATE TABLE IF NOT EXISTS file_operation_journal (
            id INTEGER PRIMARY KEY,
            operation_id TEXT NOT NULL,
            kind TEXT NOT NULL CHECK(kind IN ('rename','trash','restore')),
            external_file_id INTEGER REFERENCES external_files(id),
            proposal_id INTEGER REFERENCES filename_proposals(id),
            review_id INTEGER REFERENCES duplicate_reviews(id) ON DELETE SET NULL,
            item_id INTEGER,
            source_path TEXT NOT NULL,
            target_path TEXT NOT NULL,
            expected_sha256 TEXT NOT NULL,
            expected_size INTEGER NOT NULL,
            expected_path_version INTEGER NOT NULL,
            phase TEXT NOT NULL CHECK(phase IN ('prepared','filesystem_applied','db_committed','rolled_back','recovery_required')),
            error TEXT,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_file_operation_journal_operation ON file_operation_journal(operation_id, id);
        CREATE INDEX IF NOT EXISTS idx_file_operation_journal_phase ON file_operation_journal(phase, updated_at);"#,
    },
    Migration {
        version: 11,
        description: "rust_v11_recoverable_library_item_trash",
        ddl: r#"ALTER TABLE library_items ADD COLUMN trashed_at TEXT;
        CREATE INDEX IF NOT EXISTS idx_library_items_trashed ON library_items(trashed_at, id);"#,
    },
];

/// Execute all migrations up to the latest version inside a transaction.
pub fn migrate(conn: &mut Connection) -> Result<(), StorageError> {
    let tx = conn.transaction()?;

    tx.execute_batch(
        r#"CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            checksum TEXT,
            applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );"#,
    )?;

    // Check if checksum column exists
    let has_checksum: i64 = tx.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('schema_migrations') WHERE name = 'checksum'",
        [],
        |row| row.get(0),
    )?;

    if has_checksum == 0 {
        tx.execute_batch("ALTER TABLE schema_migrations ADD COLUMN checksum TEXT;")?;
    }

    let mut applied = HashMap::new();
    {
        let mut stmt = tx.prepare("SELECT version, checksum FROM schema_migrations")?;
        let rows = stmt.query_map([], |row| {
            let v: i64 = row.get(0)?;
            let cs: Option<String> = row.get(1)?;
            Ok((usize::try_from(v).unwrap_or(0), cs))
        })?;

        for r in rows {
            let (v, cs) = r?;
            applied.insert(v, cs);
        }
    }

    for m in MIGRATIONS {
        let expected_checksum = compute_checksum(m.ddl);
        if let Some(existing_cs) = applied.get(&m.version) {
            if let Some(cs) = existing_cs {
                if cs != &expected_checksum {
                    tx.execute(
                        "UPDATE schema_migrations SET checksum = ? WHERE version = ?",
                        params![expected_checksum, m.version as i64],
                    )?;
                }
            } else {
                tx.execute(
                    "UPDATE schema_migrations SET checksum = ? WHERE version = ?",
                    params![expected_checksum, m.version as i64],
                )?;
            }
            continue;
        }

        tx.execute_batch(m.ddl)
            .map_err(|e| StorageError::Migration {
                version: m.version,
                message: format!("{}: {:?}", e, e),
            })?;

        tx.execute(
            "INSERT INTO schema_migrations (version, checksum) VALUES (?, ?)",
            params![m.version as i64, expected_checksum],
        )?;
    }

    tx.commit()?;
    Ok(())
}
