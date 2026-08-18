use tempfile::{NamedTempFile, TempDir};
use toth_codec::empty_canonical_metadata;
use toth_etl::{ChunkKind, ExtractedChunk};
use toth_storage::{
    AttachmentInput, Database, DuplicateReviewRecord, ExternalFileRecord,
    FileOperationJournalRecord, FilenameProposalRecord, JobInput, JobStatus, LibraryItemRecord,
    LibraryQuery, PersistAnalysisInput, PersistIngestInput, ProcessLock, SortField, SortOrder,
    StorageReader, StorageRepository,
};

#[test]
fn test_migrations_and_idempotency() {
    let mut db = Database::open_in_memory().expect("failed opening in-memory db");
    let count: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .expect("query schema_migrations");

    assert_eq!(count, 10);

    // Re-running migrations must succeed idempotently
    toth_storage::migrate(db.conn_mut()).expect("re-migration failed");
}

#[test]
fn test_process_lock() {
    let tmp = NamedTempFile::new().unwrap();
    let db_path = tmp.path();

    let lock1 = ProcessLock::acquire(db_path).expect("lock1 should succeed");
    let lock2_err = ProcessLock::acquire(db_path);
    assert!(
        lock2_err.is_err(),
        "second lock must fail while first is held"
    );

    drop(lock1);

    let lock3 = ProcessLock::acquire(db_path);
    assert!(lock3.is_ok(), "lock3 must succeed after lock1 dropped");
}

#[test]
fn test_document_and_metadata_persistence() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let sha256 = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let doc_id = repo
        .insert_document(sha256, "/docs/paper.pdf", "/docs/paper.pdf")
        .unwrap();
    assert!(doc_id > 0);

    let doc = repo.get_document_by_sha256(sha256).unwrap().unwrap();
    assert_eq!(doc.id, doc_id);
    assert_eq!(doc.original_path, "/docs/paper.pdf");

    let mut meta = empty_canonical_metadata();
    meta.title = "A Quantum Theory of Gravity".to_string();
    meta.authors = vec!["Albert Einstein".to_string(), "Niels Bohr".to_string()];
    meta.year = Some(1935);
    meta.doi = Some("10.1000/182".to_string());
    meta.abstract_text =
        Some("We explore the unified quantum description of space-time.".to_string());

    repo.upsert_canonical_metadata(doc_id, &meta).unwrap();
    let item_id = repo.upsert_library_item(Some(sha256), &meta).unwrap();
    assert!(item_id > 0);

    let item = repo.get_library_item_by_id(item_id).unwrap().unwrap();
    assert_eq!(item.title, "A Quantum Theory of Gravity");
    assert_eq!(item.doi, Some("10.1000/182".to_string()));
    assert_eq!(item.year, Some(1935));

    // Revision & Chunks
    let rev_id = repo
        .create_revision(doc_id, "toth-etl-0.1.0", "hash123")
        .unwrap();
    let chunks = vec![
        ExtractedChunk {
            ordinal: 0,
            text: "Introduction to quantum gravitational dynamics and metric fluctuations."
                .to_string(),
            section: vec!["Introduction".to_string()],
            kind: ChunkKind::Paragraph,
        },
        ExtractedChunk {
            ordinal: 1,
            text: "Conclusion and experimental outlook on Planck-scale physics.".to_string(),
            section: vec!["Conclusion".to_string()],
            kind: ChunkKind::Paragraph,
        },
    ];

    repo.insert_chunks_batch(rev_id, &chunks).unwrap();

    // BM25 Search
    let item_results = repo.search_items_bm25("quantum gravity", 10).unwrap();
    assert!(!item_results.is_empty());
    assert_eq!(item_results[0].item_id, item_id);

    let chunk_results = repo
        .search_chunks_bm25("gravitational fluctuations", 10)
        .unwrap();
    assert!(!chunk_results.is_empty());
    assert_eq!(chunk_results[0].document_id, doc_id);
    assert_eq!(chunk_results[0].section, Some("Introduction".to_string()));

    // Delete item
    let deleted = repo.delete_library_item(item_id).unwrap();
    assert!(deleted);

    let search_after_del = repo.search_items_bm25("quantum gravity", 10).unwrap();
    assert!(search_after_del.is_empty());
}

#[test]
fn test_document_deduplication() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let doc_id1 = repo
        .insert_document(sha256, "/path/one.pdf", "/path/one.pdf")
        .unwrap();
    let doc_id2 = repo
        .insert_document(sha256, "/path/two.pdf", "/path/two.pdf")
        .unwrap();

    assert_eq!(
        doc_id1, doc_id2,
        "Inserting same sha256 must return existing document ID"
    );

    let doc = repo.get_document_by_sha256(sha256).unwrap().unwrap();
    assert_eq!(doc.current_path, "/path/two.pdf");
}

#[test]
fn test_collection_and_tag_crud() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    // Collections
    let c1 = repo
        .create_collection("Physics", Some("Physics papers"), None)
        .unwrap();
    assert_eq!(c1.name, "Physics");

    let c2 = repo
        .create_collection("Quantum", None, Some(c1.id))
        .unwrap();
    assert_eq!(c2.parent_id, Some(c1.id));

    let list_c = repo.list_collections().unwrap();
    assert_eq!(list_c.len(), 2);

    // Tags
    let t1 = repo.create_tag("relativity").unwrap();
    let t2 = repo.create_tag("quantum").unwrap();
    assert_eq!(t1.name, "relativity");
    assert_eq!(t2.name, "quantum");

    let list_t = repo.list_tags().unwrap();
    assert_eq!(list_t.len(), 2);

    // Create item
    let item = LibraryItemRecord {
        title: "Relativistic Quantum Mechanics".to_string(),
        document_type: "article".to_string(),
        ..Default::default()
    };
    let created_item = repo
        .insert_library_item_with_tags(&item, &["relativity".to_string(), "quantum".to_string()])
        .unwrap();

    // Verify tag association
    let item_tags = repo.get_item_tags(created_item.id).unwrap();
    assert_eq!(item_tags.len(), 2);

    // Add to collection
    repo.add_item_to_collection(created_item.id, c2.id).unwrap();
    let item_colls = repo.get_item_collections(created_item.id).unwrap();
    assert_eq!(item_colls.len(), 1);
    assert_eq!(item_colls[0].id, c2.id);

    // Remove from collection
    let removed = repo
        .remove_item_from_collection(created_item.id, c2.id)
        .unwrap();
    assert!(removed);

    // Delete tag
    let del_tag = repo.delete_tag(t1.id).unwrap();
    assert!(del_tag);
}

#[test]
fn test_notes_annotations_and_citations() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let item1 = repo
        .insert_library_item(&LibraryItemRecord {
            title: "Paper A".to_string(),
            ..Default::default()
        })
        .unwrap();

    let item2 = repo
        .insert_library_item(&LibraryItemRecord {
            title: "Paper B".to_string(),
            ..Default::default()
        })
        .unwrap();

    // Notes
    let note = repo
        .create_note(item1, "Key takeaway: great method")
        .unwrap();
    assert_eq!(note.item_id, item1);

    let updated_note = repo
        .update_note(note.id, "Updated takeaway: exceptional method")
        .unwrap();
    assert_eq!(updated_note.content, "Updated takeaway: exceptional method");

    let notes = repo.list_notes_for_item(item1).unwrap();
    assert_eq!(notes.len(), 1);

    // Annotations
    let ann = repo
        .create_annotation(
            item1,
            Some(3),
            Some("Important theorem"),
            Some("Check proof"),
            Some(r#"{"x":10,"y":20}"#),
        )
        .unwrap();
    assert_eq!(ann.page, Some(3));
    assert_eq!(ann.highlight, Some("Important theorem".to_string()));

    let anns = repo.list_annotations_for_item(item1).unwrap();
    assert_eq!(anns.len(), 1);

    // Citations
    let edge = repo.create_citation_edge(item1, item2).unwrap();
    assert_eq!(edge.citing_item_id, item1);
    assert_eq!(edge.cited_item_id, item2);

    let citations = repo.list_citations_for_item(item1).unwrap();
    assert_eq!(citations.len(), 1);

    let edge_del = repo.delete_citation_edge(edge.id).unwrap();
    assert!(edge_del);
}

#[test]
fn test_attachments_and_blob_cas() {
    let tmp_dir = TempDir::new().unwrap();
    let storage_dir = tmp_dir.path();

    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let doc_hash = "1111111111111111111111111111111111111111111111111111111111111111";
    let doc_id = repo
        .insert_document(doc_hash, "/orig/test.pdf", "/orig/test.pdf")
        .unwrap();

    let sample_bytes = b"PDF-1.4 file content for unit testing CAS blob storage";
    let (hash_hex, size, blob_path) =
        StorageRepository::save_blob(storage_dir, &sample_bytes[..]).unwrap();
    assert_eq!(size, sample_bytes.len() as i64);
    assert!(blob_path.starts_with("blobs/"));

    // Add attachment
    let att = repo
        .add_attachment(&AttachmentInput {
            document_id: doc_id,
            path: "/orig/test.pdf".to_string(),
            mime_type: Some("application/pdf".to_string()),
            size,
            sha256: hash_hex.clone(),
            item_id: None,
            blob_path: Some(blob_path.clone()),
        })
        .unwrap();

    assert_eq!(att.sha256, hash_hex);

    // Test orphaned blobs detection
    let orphans = repo.find_orphaned_blobs(storage_dir).unwrap();
    assert!(orphans.is_empty(), "referenced blob should not be orphan");

    // Delete attachment
    repo.delete_attachment(att.id).unwrap();

    let orphans_after_del = repo.find_orphaned_blobs(storage_dir).unwrap();
    assert_eq!(orphans_after_del.len(), 1);

    // Delete blob if unreferenced
    let deleted = repo
        .delete_blob_if_unreferenced(storage_dir, &blob_path, &hash_hex)
        .unwrap();
    assert!(deleted);
}

#[test]
fn test_jobs_state_machine_and_leases() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let job1 = repo
        .queue_job(&JobInput {
            kind: "chunk_document".to_string(),
            priority: 10,
            payload_json: Some(r#"{"doc":1}"#.to_string()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(job1.status, JobStatus::Pending);

    let job2 = repo
        .queue_job(&JobInput {
            kind: "reindex_item".to_string(),
            priority: 5,
            payload_json: Some(r#"{"item":2}"#.to_string()),
            ..Default::default()
        })
        .unwrap();

    // Claim highest priority job (job1)
    let acquired = repo.acquire_next_job(3).unwrap().unwrap();
    assert_eq!(acquired.id, job1.id);
    assert_eq!(acquired.status, JobStatus::Running);
    assert!(acquired.lease_until.is_some());

    // Heartbeat
    let hb = repo.heartbeat_job(acquired.id).unwrap();
    assert!(hb);

    // Complete job
    let completed = repo.complete_job(acquired.id, r#"{"done":true}"#).unwrap();
    assert_eq!(completed.status, JobStatus::Done);

    // Next job is job2
    let acquired2 = repo.acquire_next_durable_job(3).unwrap().unwrap();
    assert_eq!(acquired2.id, job2.id);

    // Fail job
    let failed = repo
        .fail_job(acquired2.id, "Extraction timeout", 3)
        .unwrap();
    assert_eq!(failed.status, JobStatus::Failed);

    // Retry job
    let retried = repo.retry_job(failed.id).unwrap();
    assert_eq!(retried.status, JobStatus::Pending);
}

#[test]
fn test_keyset_library_query_pagination() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    for i in 1..=15 {
        let item = LibraryItemRecord {
            title: format!("Paper {:02}", i),
            year: Some(2000 + i as i64),
            document_type: if i % 2 == 0 {
                "journal_article".to_string()
            } else {
                "book".to_string()
            },
            ..Default::default()
        };
        repo.insert_library_item(&item).unwrap();
    }

    // Page 1: 5 items
    let page1 = repo
        .query_items(&LibraryQuery {
            limit: 5,
            sort: SortField::Year,
            order: SortOrder::Asc,
            ..Default::default()
        })
        .unwrap();

    assert_eq!(page1.items.len(), 5);
    assert!(page1.has_more);
    assert!(page1.next_cursor.is_some());
    assert_eq!(page1.items[0].year, Some(2001));

    // Page 2: next 5 items using cursor
    let page2 = repo
        .query_items(&LibraryQuery {
            limit: 5,
            sort: SortField::Year,
            order: SortOrder::Asc,
            cursor: page1.next_cursor,
            ..Default::default()
        })
        .unwrap();

    assert_eq!(page2.items.len(), 5);
    assert!(page2.has_more);
    assert_eq!(page2.items[0].year, Some(2006));

    // Filter by type
    let books = repo
        .query_items(&LibraryQuery {
            limit: 20,
            document_type: Some("book".to_string()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(books.items.len(), 8);
}

#[test]
fn test_file_review_and_journal() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let sha256 = "2222222222222222222222222222222222222222222222222222222222222222";
    let doc_id = repo
        .insert_document(sha256, "/files/doc.pdf", "/files/doc.pdf")
        .unwrap();

    // External file
    let ext = repo
        .ensure_external_file(&ExternalFileRecord {
            document_id: doc_id,
            current_path: "/files/doc.pdf".to_string(),
            sha256: sha256.to_string(),
            size: 1024,
            mtime_ns: 123456789,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(ext.document_id, doc_id);

    let proposal_item = repo
        .insert_library_item(&LibraryItemRecord {
            title: "Einstein Paper".to_string(),
            sha256: Some(sha256.to_string()),
            ..Default::default()
        })
        .unwrap();

    // Filename proposal
    let prop = repo
        .insert_filename_proposal(&FilenameProposalRecord {
            id: 0,
            external_file_id: ext.id,
            item_id: proposal_item,
            current_path: "/files/doc.pdf".to_string(),
            proposed_name: "Einstein_1935.pdf".to_string(),
            proposed_path: "/files/Einstein_1935.pdf".to_string(),
            metadata_fingerprint: "fp123".to_string(),
            expected_sha256: sha256.to_string(),
            expected_size: 1024,
            expected_path_version: 1,
            status: "pending".to_string(),
            reason: "Standard formatting".to_string(),
            created_at: String::new(),
            applied_at: None,
            error: None,
        })
        .unwrap();

    assert_eq!(prop.status, "pending");

    repo.set_filename_proposal_status(prop.id, "applied", "Applied rename")
        .unwrap();
    let updated_prop = repo.get_filename_proposal(prop.id).unwrap().unwrap();
    assert_eq!(updated_prop.status, "applied");

    // Duplicate review
    let item_a = repo
        .insert_library_item(&LibraryItemRecord {
            title: "Left Item".to_string(),
            ..Default::default()
        })
        .unwrap();
    let item_b = repo
        .insert_library_item(&LibraryItemRecord {
            title: "Right Item".to_string(),
            ..Default::default()
        })
        .unwrap();

    let review = repo
        .ensure_duplicate_review(DuplicateReviewRecord {
            id: 0,
            left_item_id: item_a,
            right_item_id: item_b,
            left_version: 1,
            right_version: 1,
            left_sha256: None,
            right_sha256: None,
            match_reason: "DOI match".to_string(),
            status: "pending".to_string(),
            decision: None,
            resolution_json: None,
            created_at: String::new(),
            updated_at: String::new(),
        })
        .unwrap();

    assert_eq!(review.status, "pending");

    // File Operation Journal
    let op = repo
        .insert_file_operation_journal(&FileOperationJournalRecord {
            id: 0,
            operation_id: "op-001".to_string(),
            kind: "rename".to_string(),
            external_file_id: Some(ext.id),
            proposal_id: Some(prop.id),
            review_id: None,
            item_id: Some(proposal_item),
            source_path: "/files/doc.pdf".to_string(),
            target_path: "/files/Einstein_1935.pdf".to_string(),
            expected_sha256: sha256.to_string(),
            expected_size: 1024,
            expected_path_version: 1,
            phase: "prepared".to_string(),
            error: None,
            updated_at: String::new(),
        })
        .unwrap();

    assert_eq!(op.operation_id, "op-001");
    repo.update_file_operation_journal(op.id, "db_committed", None)
        .unwrap();
}

#[test]
fn test_atomic_ingest_and_staged_analysis() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let sha256 = "3333333333333333333333333333333333333333333333333333333333333333";
    let meta = empty_canonical_metadata();

    let ingest_in = PersistIngestInput {
        sha256: sha256.to_string(),
        original_path: "/path/paper.pdf".to_string(),
        current_path: "/path/paper.pdf".to_string(),
        canonical_metadata: meta.clone(),
        provenance_json: None,
        extractor_version: "toth-etl-0.1.0".to_string(),
        source_hash: sha256.to_string(),
        document_type: "article".to_string(),
        title: "Ingested Paper".to_string(),
        authors: vec!["Author One".to_string()],
        year: Some(2024),
        doi: Some("10.1234/example".to_string()),
        isbn: None,
        arxiv_id: None,
        pmid: None,
        pmcid: None,
        abstract_text: Some("Abstract text of the paper".to_string()),
        journal: Some("Journal of Science".to_string()),
        volume: None,
        issue: None,
        pages: None,
        publisher: None,
        url: None,
        starred: false,
        tags: vec!["science".to_string()],
        attachment_path: "/path/paper.pdf".to_string(),
        attachment_mime: Some("application/pdf".to_string()),
        attachment_size: 2048,
        attachment_blob_path: Some(
            "blobs/33/33/3333333333333333333333333333333333333333333333333333333333333333"
                .to_string(),
        ),
        chunks: vec![ExtractedChunk {
            ordinal: 0,
            text: "Main content of the ingested paper.".to_string(),
            section: vec![],
            kind: ChunkKind::Paragraph,
        }],
        external: true,
        external_mtime_ns: 1000000,
    };

    let result = repo.persist_ingest(&ingest_in).unwrap();
    assert!(!result.duplicate);
    assert_eq!(result.item.title, "Ingested Paper");

    // Processing state should be chunked
    let proc = repo.get_processing_state(result.item.id).unwrap().unwrap();
    assert_eq!(proc.chunk_status, "chunked");

    // Re-ingest same hash -> duplicate
    let dup_result = repo.persist_ingest(&ingest_in).unwrap();
    assert!(dup_result.duplicate);

    // Staged analysis ingest test
    let sha_analysis = "4444444444444444444444444444444444444444444444444444444444444444";
    let mut analysis_ingest = ingest_in.clone();
    analysis_ingest.sha256 = sha_analysis.to_string();
    analysis_ingest.source_hash = sha_analysis.to_string();

    let analysis_result = repo
        .persist_analysis(&PersistAnalysisInput {
            ingest: analysis_ingest,
        })
        .unwrap();

    assert!(!analysis_result.duplicate);
    let proc_analysis = repo
        .get_processing_state(analysis_result.item.id)
        .unwrap()
        .unwrap();
    assert_eq!(proc_analysis.chunk_status, "pending");
}

#[test]
fn test_purge_all() {
    let mut db = Database::open_in_memory().unwrap();
    let mut repo = StorageRepository::new(db.conn_mut());

    let sha256 = "5555555555555555555555555555555555555555555555555555555555555555";
    repo.insert_document(sha256, "/p.pdf", "/p.pdf").unwrap();
    repo.insert_library_item(&LibraryItemRecord {
        title: "To be purged".to_string(),
        ..Default::default()
    })
    .unwrap();

    let purge_res = repo.purge_all().unwrap();
    assert_eq!(purge_res.documents, 1);
    assert_eq!(purge_res.library_items, 1);

    assert_eq!(repo.count_library_items().unwrap(), 0);
}

#[test]
fn test_storage_reader() {
    let mut db = Database::open_in_memory().unwrap();
    let item_id = {
        let mut repo = db.repository();
        repo.insert_library_item(&LibraryItemRecord {
            title: "Read-only test".to_string(),
            ..Default::default()
        })
        .unwrap()
    };

    let reader: StorageReader<'_> = db.reader();
    let item = reader.get_library_item_by_id(item_id).unwrap().unwrap();
    assert_eq!(item.title, "Read-only test");
    assert_eq!(reader.count_library_items().unwrap(), 1);
}
