use nib_app::*;
use rusqlite::params;
use tempfile::tempdir;

#[tokio::test]
async fn test_service_health_and_lifecycle() {
    let service = ServiceImpl::open_in_memory(None).expect("failed to open in-memory service");
    let health = service.health().await.expect("health check failed");

    assert_eq!(health.status, "ready");
    assert_eq!(health.version, "1.0.0");
    assert!(health.etl_reachable);
    assert!(health.enrichment_available);
    assert_eq!(health.search_index_status, "ready");
    assert_eq!(health.database_info.status, "connected");
}

#[tokio::test]
async fn test_database_revision_sees_other_connection_commits() {
    let tempdir = tempdir().expect("failed to create temporary database directory");
    let database_path = tempdir.path().join("nib.db");
    let attachment_dir = tempdir.path().join("attachments");
    let config = || Config {
        data_dir: tempdir.path().to_path_buf(),
        database_path: database_path.clone(),
        index_database_path: tempdir.path().join("nib.index.db"),
        attachment_dir: attachment_dir.clone(),
        lock_path: tempdir.path().join("nib.lock"),
        provider_cache_path: tempdir.path().join("cache"),
        ..Config::default()
    };
    let writer = ServiceImpl::open(&database_path, Some(config())).expect("writer");
    let reader = ServiceImpl::open_readonly(&database_path, Some(config())).expect("reader");
    let before = reader.database_revision().await.expect("initial revision");

    writer
        .create_item(LibraryItemInput {
            title: "External commit".to_string(),
            ..Default::default()
        })
        .await
        .expect("create item");

    let after = reader.database_revision().await.expect("updated revision");
    assert_ne!(before, after);
}

#[tokio::test]
async fn test_library_crud_and_versioning() {
    let service = ServiceImpl::open_in_memory(None).expect("failed to open in-memory service");

    // 1. Create item
    let input = LibraryItemInput {
        title: "Deep Learning Foundations".to_string(),
        authors: vec!["Yann LeCun".to_string(), "Yoshua Bengio".to_string()],
        year: Some(2015),
        doi: Some("10.1038/nature14539".to_string()),
        journal: Some("Nature".to_string()),
        tags: Some(vec!["ai".to_string(), "neural-nets".to_string()]),
        starred: Some(true),
        ..Default::default()
    };

    let item = service
        .create_item(input)
        .await
        .expect("create item failed");
    assert_eq!(item.title, "Deep Learning Foundations");
    assert_eq!(item.authors.len(), 2);
    assert_eq!(item.year, Some(2015));
    assert_eq!(item.doi, Some("10.1038/nature14539".to_string()));
    assert_eq!(item.version, 1);
    assert!(item.starred);

    // 2. Get item
    let fetched = service
        .get_item(item.id)
        .await
        .expect("get item failed")
        .expect("item not found");
    assert_eq!(fetched.id, item.id);
    assert_eq!(fetched.title, item.title);

    // 3. List items
    let list = service
        .list_items(Pagination {
            limit: 10,
            offset: 0,
        })
        .await
        .expect("list items failed");
    assert_eq!(list.len(), 1);

    // 4. Update item with correct expected version
    let mut update_input = LibraryItemInput {
        title: "Deep Learning Foundations (2nd Edition)".to_string(),
        authors: item.authors.clone(),
        year: Some(2016),
        doi: item.doi.clone(),
        journal: item.journal.clone(),
        starred: Some(item.starred),
        ..Default::default()
    };
    let updated = service
        .update_item_versioned(item.id, update_input.clone(), Some(1))
        .await
        .expect("update item versioned failed");
    assert_eq!(updated.version, 2);
    assert_eq!(updated.title, "Deep Learning Foundations (2nd Edition)");

    // 5. Update item with stale version should fail with Conflict
    update_input.title = "Stale update".to_string();
    let conflict_err = service
        .update_item_versioned(item.id, update_input, Some(1))
        .await;
    assert!(matches!(conflict_err, Err(AppError::Conflict(_))));

    // 6. Delete item
    let deleted = service
        .delete_item(item.id)
        .await
        .expect("delete item failed");
    assert!(deleted);
    assert!(service.get_item(item.id).await.unwrap().is_none());
}

#[tokio::test]
async fn test_trash_hides_items_from_library_and_restore_preserves_them() {
    let service = ServiceImpl::open_in_memory(None).expect("open service");
    let item = service
        .create_item(LibraryItemInput {
            title: "Recoverable reference".to_string(),
            ..Default::default()
        })
        .await
        .expect("create item");
    let note = service
        .create_note(NoteInput {
            item_id: item.id,
            content: "Keep this note while trashed".to_string(),
        })
        .await
        .expect("create note");

    assert!(service.trash_item(item.id).await.unwrap());
    assert!(!service.trash_item(item.id).await.unwrap());
    assert!(service
        .list_items(Pagination::default())
        .await
        .unwrap()
        .is_empty());
    assert!(service
        .list_items_page(0, 20)
        .await
        .unwrap()
        .items
        .is_empty());
    assert_eq!(
        service
            .query_items(LibraryQuery::default())
            .await
            .unwrap()
            .total_count,
        0
    );
    let search = service
        .search(SearchQuery {
            query: "Recoverable".to_string(),
            scope: SearchScope::Items,
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(search.matches.is_empty());
    assert_eq!(service.list_trashed_items().await.unwrap()[0].id, item.id);
    assert_eq!(
        service.get_item(item.id).await.unwrap().unwrap().title,
        "Recoverable reference"
    );
    assert_eq!(
        service.get_note(note.id).await.unwrap().unwrap().content,
        note.content
    );

    assert!(service.restore_item(item.id).await.unwrap());
    assert!(!service.restore_item(item.id).await.unwrap());
    assert_eq!(
        service
            .list_items(Pagination::default())
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(service.list_trashed_items().await.unwrap().is_empty());
}

#[tokio::test]
async fn test_delete_indexed_item_removes_document_chunks_and_allows_reindexing() {
    let tmp = tempdir().unwrap();
    let source = tmp.path().join("delete-me.txt");
    std::fs::write(
        &source,
        "A document that can be deleted\n\nIts chunks must disappear before it is indexed again.",
    )
    .unwrap();
    let service = ServiceImpl::open_in_memory(None).unwrap();

    let first = service
        .index_paths(
            std::slice::from_ref(&source),
            IndexOptions {
                enrich: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(first.indexed_documents, 1);

    let item = service
        .list_items(Pagination::default())
        .await
        .unwrap()
        .pop()
        .expect("indexed item missing");
    assert!(service.delete_item(item.id).await.unwrap());

    let database = service.db();
    let database = database.lock().await;
    for table in [
        "library_items",
        "documents",
        "revisions",
        "chunks",
        "document_processing",
    ] {
        let count: i64 = database
            .conn()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0, "{table} should be empty after deletion");
    }
    drop(database);

    let second = service
        .index_paths(
            std::slice::from_ref(&source),
            IndexOptions {
                enrich: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(second.indexed_documents, 1);
    assert_eq!(second.skipped_documents, 0);
    assert_eq!(
        service
            .list_items(Pagination::default())
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn test_collections_and_tags() {
    let service = ServiceImpl::open_in_memory(None).expect("failed to open in-memory service");

    let item = service
        .create_item(LibraryItemInput {
            title: "Attention Is All You Need".to_string(),
            authors: vec!["Ashish Vaswani".to_string()],
            year: Some(2017),
            ..Default::default()
        })
        .await
        .expect("create item failed");

    // Collection test
    let col = service
        .create_collection(CollectionInput {
            name: "Transformers".to_string(),
            description: Some("LLM research".to_string()),
            parent_id: None,
        })
        .await
        .expect("create collection failed");
    assert_eq!(col.name, "Transformers");

    service
        .add_item_to_collection(item.id, col.id)
        .await
        .expect("add item to collection failed");

    let item_cols = service
        .list_item_collections(item.id)
        .await
        .expect("list item collections failed");
    assert_eq!(item_cols.len(), 1);
    assert_eq!(item_cols[0].id, col.id);

    service
        .remove_item_from_collection(item.id, col.id)
        .await
        .expect("remove item from collection failed");
    assert_eq!(
        service.list_item_collections(item.id).await.unwrap().len(),
        0
    );

    // Tag test
    let tag = service
        .create_tag("deep-learning")
        .await
        .expect("create tag failed");
    service
        .add_tag_to_item(item.id, tag.id)
        .await
        .expect("add tag failed");

    let tags = service
        .list_item_tags(item.id)
        .await
        .expect("list tags failed");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].name, "deep-learning");

    service
        .remove_tag_from_item(item.id, tag.id)
        .await
        .expect("remove tag failed");
    assert_eq!(service.list_item_tags(item.id).await.unwrap().len(), 0);
}

#[tokio::test]
async fn test_notes_annotations_citations() {
    let service = ServiceImpl::open_in_memory(None).expect("failed to open in-memory service");

    let item1 = service
        .create_item(LibraryItemInput {
            title: "Paper One".to_string(),
            authors: vec!["Author A".to_string()],
            ..Default::default()
        })
        .await
        .unwrap();

    let item2 = service
        .create_item(LibraryItemInput {
            title: "Paper Two".to_string(),
            authors: vec!["Author B".to_string()],
            ..Default::default()
        })
        .await
        .unwrap();

    // Notes
    let note = service
        .create_note(NoteInput {
            item_id: item1.id,
            content: "Key insight: Section 3.2".to_string(),
        })
        .await
        .expect("create note failed");
    assert_eq!(note.content, "Key insight: Section 3.2");

    let notes = service.list_notes_for_item(item1.id).await.unwrap();
    assert_eq!(notes.len(), 1);

    let updated_note = service
        .update_note(note.id, "Updated note content")
        .await
        .unwrap();
    assert_eq!(updated_note.content, "Updated note content");

    service.delete_note(note.id).await.unwrap();
    assert_eq!(
        service.list_notes_for_item(item1.id).await.unwrap().len(),
        0
    );

    // Annotations
    let ann = service
        .create_annotation(AnnotationInput {
            item_id: item1.id,
            page: Some(3),
            highlight: Some("transformer architecture".to_string()),
            comment: Some("important".to_string()),
            bbox_json: None,
        })
        .await
        .unwrap();
    assert_eq!(ann.page, Some(3));

    let anns = service.list_annotations_for_item(item1.id).await.unwrap();
    assert_eq!(anns.len(), 1);
    service.delete_annotation(ann.id).await.unwrap();

    // Citations
    let edge = service
        .create_citation_edge(item1.id, item2.id)
        .await
        .expect("create citation edge failed");
    assert_eq!(edge.citing_item_id, item1.id);
    assert_eq!(edge.cited_item_id, item2.id);

    let citations = service.list_citations_for_item(item1.id).await.unwrap();
    assert_eq!(citations.len(), 1);

    service.delete_citation_edge(edge.id).await.unwrap();
    assert_eq!(
        service
            .list_citations_for_item(item1.id)
            .await
            .unwrap()
            .len(),
        0
    );
}

#[tokio::test]
async fn test_attachment_upload_and_retrieval() {
    let tmp = tempdir().unwrap();
    let mut config = Config::in_memory();
    config.attachment_dir = tmp.path().to_path_buf();

    let service = ServiceImpl::open_in_memory(Some(config)).unwrap();

    let item = service
        .create_item(LibraryItemInput {
            title: "Testing Attachments".to_string(),
            ..Default::default()
        })
        .await
        .unwrap();

    let content = b"%PDF-1.4 sample pdf content for unit testing";
    let upload = service
        .upload_attachment(item.id, "sample.pdf", content)
        .await
        .expect("upload attachment failed");

    assert_eq!(upload.attachment.path, "sample.pdf");
    assert_eq!(upload.attachment.size, content.len() as i64);
    assert!(!upload.duplicate);

    let atts = service.list_attachments(item.id).await.unwrap();
    assert_eq!(atts.len(), 1);

    let (file_path, att_record) = service
        .download_attachment(upload.attachment.id)
        .await
        .expect("download attachment failed");
    assert!(file_path.exists());
    assert_eq!(att_record.id, upload.attachment.id);

    // Orphaned blob recovery test
    let recovery = service.recover_orphaned_blobs(false).await.unwrap();
    assert_eq!(recovery.candidates.len(), 0); // Active blob is referenced

    // Delete attachment
    service
        .delete_attachment(upload.attachment.id)
        .await
        .expect("delete attachment failed");
    assert_eq!(service.list_attachments(item.id).await.unwrap().len(), 0);
}

#[tokio::test]
async fn test_ingest_and_staged_analysis() {
    let tmp = tempdir().unwrap();
    let mut config = Config::in_memory();
    config.attachment_dir = tmp.path().to_path_buf();

    let service = ServiceImpl::open_in_memory(Some(config)).unwrap();

    let text_doc = b"# Introduction\n\nThis is a sample document for staged extraction testing.\n\n## Section 2\n\nHere is some detailed text content.";
    let req = IngestRequest {
        name: "test_doc.md".to_string(),
        content: Some(text_doc.to_vec()),
        external: false,
        no_enrich: true,
        path: None,
    };

    // 1. Analyze metadata-first
    let analyzed = service.analyze(req.clone()).await.expect("analyze failed");
    assert_eq!(analyzed.metadata_status.as_deref(), Some("ready"));
    assert_eq!(analyzed.chunk_status.as_deref(), Some("pending"));

    let state = service
        .get_processing_state(analyzed.item_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.chunk_status, "pending");

    // 2. Queue chunking
    let job = service
        .queue_chunking(analyzed.item_id)
        .await
        .unwrap()
        .expect("job created");
    assert_eq!(job.kind, "chunk_document");

    // 3. Chunk item
    let chunk_res = service
        .chunk_item(analyzed.item_id)
        .await
        .expect("chunk item failed");
    assert_eq!(chunk_res.status, "chunked");
    assert!(chunk_res.chunk_count > 0);

    let state_after = service
        .get_processing_state(analyzed.item_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state_after.chunk_status, "chunked");
}

#[tokio::test]
async fn test_bm25_search_and_rebuild() {
    let tmp = tempdir().unwrap();
    let mut config = Config::in_memory();
    config.attachment_dir = tmp.path().to_path_buf();

    let service = ServiceImpl::open_in_memory(Some(config)).unwrap();

    let doc = b"# Quantum Computing\n\nQuantum algorithms like Shor's algorithm and Grover search provide exponential speedups.";
    let req = IngestRequest {
        name: "quantum.md".to_string(),
        content: Some(doc.to_vec()),
        external: false,
        no_enrich: true,
        path: None,
    };
    service.ingest(req).await.expect("ingest failed");

    // Search query
    let search_res = service
        .search(SearchQuery {
            query: "Quantum".to_string(),
            scope: SearchScope::Both,
            filter: SearchFilter::default(),
            page: Pagination::default(),
        })
        .await
        .expect("search failed");

    assert!(!search_res.matches.is_empty());
    assert!(search_res
        .matches
        .iter()
        .any(|m| m.title.contains("Quantum") || m.matched_field == "body"));

    // Rebuild FTS
    service.rebuild_fts().await.expect("rebuild fts failed");
}

#[tokio::test]
async fn test_bibliographic_import_export_and_citation() {
    let service = ServiceImpl::open_in_memory(None).unwrap();

    let bibtex_sample = r#"
@article{vaswani2017attention,
  title={Attention is all you need},
  author={Vaswani, Ashish and Shazeer, Noam and Parmar, Niki},
  journal={Advances in neural information processing systems},
  volume={30},
  year={2017}
}
"#;

    let import_res = service
        .import_content(ImportContentRequest {
            format: "bibtex".to_string(),
            content: bibtex_sample.as_bytes().to_vec(),
            source_path: None,
        })
        .await
        .expect("import content failed");

    assert_eq!(import_res.imported_count, 1);
    assert!(import_res.errors.is_empty());

    let items = service.list_items(Pagination::default()).await.unwrap();
    assert_eq!(items.len(), 1);
    let item_id = items[0].id;

    // Export items in BibTeX and CSL-JSON
    let export_bib = service
        .export_items(ExportRequest {
            format: "bibtex".to_string(),
            item_ids: vec![item_id],
        })
        .await
        .unwrap();
    assert!(export_bib.content.contains("@article"));
    assert!(export_bib.content.contains("Attention is all you need"));

    let export_csl = service
        .export_items(ExportRequest {
            format: "csljson".to_string(),
            item_ids: vec![item_id],
        })
        .await
        .unwrap();
    assert!(export_csl.content.contains("Attention is all you need"));

    // Format citations
    let cite_apa = service
        .cite_item(CiteRequest {
            item_id,
            style: "apa".to_string(),
        })
        .await
        .unwrap();
    assert!(cite_apa.citation.contains("Vaswani"));
    assert!(cite_apa.citation.contains("(2017)"));

    let cite_mla = service
        .cite_item(CiteRequest {
            item_id,
            style: "mla".to_string(),
        })
        .await
        .unwrap();
    assert!(cite_mla.citation.contains("Vaswani"));
}

#[tokio::test]
async fn test_zotero_bibtex_import_links_relative_external_attachment() {
    let tmp = tempdir().unwrap();
    let linked_path = tmp.path().join("paper.pdf");
    std::fs::write(&linked_path, b"linked paper content").unwrap();
    let bib_path = tmp.path().join("references.bib");
    let bibtex = r#"@article{linked2026,
  title={Linked paper},
  author={Researcher, Ada},
  file={Paper: paper.pdf:application/pdf}
}"#;
    std::fs::write(&bib_path, bibtex).unwrap();

    let service = ServiceImpl::open_in_memory(None).unwrap();
    let import_res = service
        .import_content(ImportContentRequest {
            format: "bibtex".to_string(),
            content: bibtex.as_bytes().to_vec(),
            source_path: Some(bib_path.to_string_lossy().into_owned()),
        })
        .await
        .unwrap();

    assert_eq!(import_res.imported_count, 1);
    assert!(import_res.errors.is_empty());
    assert!(import_res.diagnostics.is_empty());

    let item = service
        .list_items(Pagination::default())
        .await
        .unwrap()
        .remove(0);
    let attachments = service.list_attachments(item.id).await.unwrap();
    assert_eq!(attachments.len(), 1);
    assert_eq!(
        attachments[0].path,
        linked_path.canonicalize().unwrap().to_string_lossy()
    );
    assert!(attachments[0].blob_path.is_none());
    assert_eq!(attachments[0].mime_type.as_deref(), Some("application/pdf"));

    let export = service
        .export_items(ExportRequest {
            format: "zotero-bibtex".to_string(),
            item_ids: vec![item.id],
        })
        .await
        .unwrap();
    assert!(export.content.contains(&attachments[0].path));
}

#[tokio::test]
async fn test_deduplication_and_merging() {
    let service = ServiceImpl::open_in_memory(None).unwrap();

    let item1 = service
        .create_item(LibraryItemInput {
            title: "Supervised Learning with Deep Networks".to_string(),
            authors: vec!["Yann LeCun".to_string()],
            doi: Some("10.1145/dup123".to_string()),
            year: Some(2020),
            ..Default::default()
        })
        .await
        .unwrap();

    let item2 = service
        .create_item(LibraryItemInput {
            title: "Supervised Learning with Deep Networks (Extended)".to_string(),
            authors: vec!["Yann LeCun".to_string()],
            doi: Some("10.1145/dup123".to_string()),
            year: Some(2020),
            abstract_text: Some("Detailed abstract here".to_string()),
            ..Default::default()
        })
        .await
        .unwrap();

    let duplicates = service.find_duplicates().await.unwrap();
    assert_eq!(duplicates.len(), 1);
    assert!(duplicates[0].match_reason.contains("DOI match"));

    // Merge duplicate into primary
    let merged = service
        .merge_items(item1.id, item2.id)
        .await
        .expect("merge items failed");
    assert_eq!(merged.id, item1.id);
    assert_eq!(
        merged.abstract_text.as_deref(),
        Some("Detailed abstract here")
    );

    // Duplicate item2 should be deleted
    assert!(service.get_item(item2.id).await.unwrap().is_none());
}

#[tokio::test]
async fn test_purge_all() {
    let tmp = tempdir().unwrap();
    let mut config = Config::in_memory();
    config.attachment_dir = tmp.path().to_path_buf();

    let service = ServiceImpl::open_in_memory(Some(config)).unwrap();

    service
        .create_item(LibraryItemInput {
            title: "To be purged".to_string(),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(
        service
            .list_items(Pagination::default())
            .await
            .unwrap()
            .len(),
        1
    );

    let purge_report = service.purge_all().await.expect("purge failed");
    assert_eq!(purge_report.library_items, 1);
    assert!(purge_report.index_rebuilt);

    assert_eq!(
        service
            .list_items(Pagination::default())
            .await
            .unwrap()
            .len(),
        0
    );
}

#[tokio::test]
async fn test_background_index_run_reports_progress_and_completion() {
    let tmp = tempdir().unwrap();
    let source = tmp.path().join("background.txt");
    std::fs::write(&source, "Background indexing title\n\nThe document body.").unwrap();

    let service = ServiceImpl::open_in_memory(None).unwrap();
    let initial = service
        .start_index_run(
            vec![source],
            IndexOptions {
                enrich: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(initial.status, "queued");

    let mut final_run = None;
    for _ in 0..100 {
        let run = service.get_index_run(initial.id).await.unwrap().unwrap();
        if matches!(run.status.as_str(), "completed" | "failed" | "cancelled") {
            final_run = Some(run);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }

    let run = final_run.expect("background index run did not finish");
    assert_eq!(run.status, "completed");
    assert_eq!(run.total_discovered, 1);
    assert_eq!(run.indexed_documents, 1);
    assert!(run.events.iter().any(|event| event.contains("Extracting")));
}

#[tokio::test]
async fn test_zotero_bibtex_exports_external_linked_attachment() {
    let tmp = tempdir().unwrap();
    let source = tmp.path().join("paper;one.txt");
    std::fs::write(&source, "A linked paper title\n\nThe paper body.").unwrap();

    let service = ServiceImpl::open_in_memory(None).unwrap();
    let stats = service
        .index_paths(
            std::slice::from_ref(&source),
            IndexOptions {
                enrich: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(stats.indexed_documents, 1);

    let item = service
        .list_items(Pagination::default())
        .await
        .unwrap()
        .pop()
        .unwrap();
    let exported = service
        .export_items(ExportRequest {
            format: "zotero-bibtex".to_string(),
            item_ids: vec![item.id],
        })
        .await
        .unwrap();
    let absolute_source = source.canonicalize().unwrap();
    let escaped_source = absolute_source.to_string_lossy().replace(';', "\\;");
    let expected_file = format!("file = {{paper\\;one.txt:{}:text/plain}},", escaped_source);

    assert!(exported.content.contains(&expected_file));
    assert!(exported.warnings.is_empty());

    let renamed = tmp.path().join("renamed.txt");
    std::fs::rename(&source, &renamed).unwrap();
    {
        let database = service.db();
        let mut database = database.lock().await;
        database
            .conn_mut()
            .execute(
                "UPDATE external_files SET current_path = ? WHERE document_id = (SELECT document_id FROM attachments WHERE item_id = ?)",
                params![renamed.to_string_lossy(), item.id],
            )
            .unwrap();
    }
    let renamed_export = service
        .export_items(ExportRequest {
            format: "zotero-bibtex".to_string(),
            item_ids: vec![item.id],
        })
        .await
        .unwrap();
    let absolute_renamed = renamed.canonicalize().unwrap();
    let escaped_renamed = absolute_renamed.to_string_lossy().replace(';', "\\;");
    assert!(renamed_export.content.contains(&format!(
        "file = {{paper\\;one.txt:{}:text/plain}},",
        escaped_renamed
    )));
    assert!(renamed_export.warnings.is_empty());

    std::fs::remove_file(&renamed).unwrap();
    let missing = service
        .export_items(ExportRequest {
            format: "zotero-bibtex".to_string(),
            item_ids: vec![item.id],
        })
        .await
        .unwrap();
    assert!(!missing.content.contains("file ="));
    assert_eq!(missing.warnings.len(), 1);
}
