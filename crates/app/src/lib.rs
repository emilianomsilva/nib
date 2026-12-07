//! Central domain application service layer in pure Rust for Nib.

pub mod annotations;
pub mod attachments;
pub mod backup;
pub mod citations;
pub mod collections;
pub mod config;
pub mod dedup;
pub mod enrichment;
pub mod error;
pub mod export;
pub mod file_review;
pub mod health;
pub mod import;
pub mod index_runs;
pub mod indexing_pipeline;
pub mod ingest;
pub mod jobs;
pub mod library;
pub mod notes;
pub mod purge;
pub mod saved_searches;
pub mod search;
pub mod staged;
pub mod stats;
pub mod stencils;
pub mod tags;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use nib_enrich::EnrichmentEngine;
use nib_etl::metadata::CanonicalMetadata;
use nib_etl::ExtractOptions;
use nib_storage::Database;
use tokio::sync::{watch, Mutex};

pub use annotations::{Annotation, AnnotationInput};
pub use attachments::BlobGcResult;
pub use attachments::{Attachment, AttachmentUploadResult, BlobRecoveryReport};
pub use citations::CitationEdge;
pub use collections::{Collection, CollectionInput};
pub use config::Config;
pub use dedup::{
    DedupCandidate, DedupResult, DuplicateFile, DuplicateResolutionRequest,
    DuplicateResolutionResult, DuplicateReview,
};
pub use enrichment::{
    EnrichAllStats, EnrichMetadataRequest, EnrichMetadataResult, EnrichRequest, EnrichResult,
    EnrichmentApplyRequest, EnrichmentApplyResult, EnrichmentFieldChange, EnrichmentPreviewRequest,
    EnrichmentReport,
};
pub use error::AppError;
pub use export::{CiteRequest, CiteResult, ExportRequest, ExportResult};
pub use file_review::{
    FileOperationStatus, FilenameProposal, FilenameProposalApplyRequest,
    FilenameProposalApplyResult, FilenameProposalPreview, FilenameProposalPreviewRequest,
};
pub use health::{DatabaseInfo, HealthStatus, ItemTypeDescriptor, SchemaDescriptor};
pub use import::{ImportContentRequest, ImportDiagnostic, ImportRequest, ImportResult};
pub use index_runs::{IndexRun, IndexRunRegistry};
pub use indexing_pipeline::{
    compute_file_sha256, discover_files, existing_document_hashes, DiscoveredFile, IndexOptions,
    IndexPipeline, IndexProgressEvent, IndexStats,
};
pub use ingest::{IngestRequest, IngestResult};
pub use jobs::JobView;
pub use library::{ItemPage, LibraryItem, LibraryItemInput, LibraryPage, LibraryQuery, Pagination};
pub use notes::{Note, NoteInput};
pub use purge::PurgeReport;
pub use saved_searches::SavedSearch;
pub use search::{
    HighlightSpan, PageInfo, SearchFilter, SearchMatchResult, SearchQuery, SearchResult,
    SearchScope, SearchScoreComponents, SnippetResult,
};
pub use staged::{Chunk, ChunkPage, ChunkResult, ProcessingState};
pub use stats::{FormatCount, StatsResult, TypeCount};
pub use tags::Tag;

/// Central domain application service interface.
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait Service: Send + Sync {
    // Health diagnostics
    async fn health(&self) -> Result<HealthStatus, AppError>;
    async fn stats(&self) -> Result<StatsResult, AppError>;
    async fn database_revision(&self) -> Result<i64, AppError>;

    // Ingestion & Staged extraction
    async fn ingest(&self, req: IngestRequest) -> Result<IngestResult, AppError>;
    async fn analyze(&self, req: IngestRequest) -> Result<IngestResult, AppError>;
    async fn index_paths(
        &self,
        targets: &[PathBuf],
        options: IndexOptions,
    ) -> Result<IndexStats, AppError>;
    async fn start_index_run(
        &self,
        targets: Vec<PathBuf>,
        options: IndexOptions,
    ) -> Result<IndexRun, AppError>;
    async fn get_index_run(&self, id: u64) -> Result<Option<IndexRun>, AppError>;
    async fn cancel_index_run(&self, id: u64) -> Result<IndexRun, AppError>;
    async fn queue_chunking(&self, item_id: i64) -> Result<Option<JobView>, AppError>;
    async fn chunk_item(&self, item_id: i64) -> Result<ChunkResult, AppError>;
    async fn get_processing_state(&self, item_id: i64)
        -> Result<Option<ProcessingState>, AppError>;
    async fn list_processing_states(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ProcessingState>, AppError>;
    async fn list_item_chunks(
        &self,
        item_id: i64,
        after: i64,
        limit: usize,
    ) -> Result<ChunkPage, AppError>;
    async fn get_chunk(&self, id: i64) -> Result<Option<Chunk>, AppError>;

    // Deterministic BM25 Search
    async fn search(&self, req: SearchQuery) -> Result<SearchResult, AppError>;
    async fn rebuild_fts(&self) -> Result<(), AppError>;
    async fn query_items(&self, query: LibraryQuery) -> Result<LibraryPage, AppError>;
    async fn get_schema(&self) -> Result<SchemaDescriptor, AppError>;

    // Library Items CRUD with optimistic locking
    async fn get_item(&self, id: i64) -> Result<Option<LibraryItem>, AppError>;
    async fn list_items(&self, page: Pagination) -> Result<Vec<LibraryItem>, AppError>;
    async fn list_items_page(&self, after_id: i64, limit: usize) -> Result<ItemPage, AppError>;
    async fn create_item(&self, input: LibraryItemInput) -> Result<LibraryItem, AppError>;
    async fn update_item_versioned(
        &self,
        id: i64,
        input: LibraryItemInput,
        expected_version: Option<i64>,
    ) -> Result<LibraryItem, AppError>;
    async fn trash_item(&self, id: i64) -> Result<bool, AppError>;
    async fn restore_item(&self, id: i64) -> Result<bool, AppError>;
    async fn list_trashed_items(&self) -> Result<Vec<LibraryItem>, AppError>;
    async fn delete_item(&self, id: i64) -> Result<bool, AppError>;
    async fn get_item_metadata(&self, id: i64) -> Result<CanonicalMetadata, AppError>;
    async fn update_item_metadata(
        &self,
        id: i64,
        meta: &CanonicalMetadata,
        expected_version: Option<i64>,
    ) -> Result<(LibraryItem, CanonicalMetadata), AppError>;

    // Collections CRUD
    async fn create_collection(&self, input: CollectionInput) -> Result<Collection, AppError>;
    async fn list_collections(&self) -> Result<Vec<Collection>, AppError>;
    async fn get_collection(&self, id: i64) -> Result<Option<Collection>, AppError>;
    async fn delete_collection(&self, id: i64) -> Result<bool, AppError>;
    async fn add_item_to_collection(
        &self,
        item_id: i64,
        collection_id: i64,
    ) -> Result<(), AppError>;
    async fn remove_item_from_collection(
        &self,
        item_id: i64,
        collection_id: i64,
    ) -> Result<(), AppError>;
    async fn list_item_collections(&self, item_id: i64) -> Result<Vec<Collection>, AppError>;

    // Tags CRUD
    async fn create_tag(&self, name: &str) -> Result<Tag, AppError>;
    async fn list_tags(&self) -> Result<Vec<Tag>, AppError>;
    async fn delete_tag(&self, id: i64) -> Result<bool, AppError>;
    async fn add_tag_to_item(&self, item_id: i64, tag_id: i64) -> Result<(), AppError>;
    async fn remove_tag_from_item(&self, item_id: i64, tag_id: i64) -> Result<(), AppError>;
    async fn list_item_tags(&self, item_id: i64) -> Result<Vec<Tag>, AppError>;

    // Notes CRUD
    async fn create_note(&self, input: NoteInput) -> Result<Note, AppError>;
    async fn get_note(&self, id: i64) -> Result<Option<Note>, AppError>;
    async fn list_notes_for_item(&self, item_id: i64) -> Result<Vec<Note>, AppError>;
    async fn update_note(&self, id: i64, content: &str) -> Result<Note, AppError>;
    async fn delete_note(&self, id: i64) -> Result<bool, AppError>;

    // Annotations CRUD
    async fn create_annotation(&self, input: AnnotationInput) -> Result<Annotation, AppError>;
    async fn get_annotation(&self, id: i64) -> Result<Option<Annotation>, AppError>;
    async fn list_annotations_for_item(&self, item_id: i64) -> Result<Vec<Annotation>, AppError>;
    async fn delete_annotation(&self, id: i64) -> Result<bool, AppError>;

    // Citations CRUD
    async fn create_citation_edge(
        &self,
        citing_id: i64,
        cited_id: i64,
    ) -> Result<CitationEdge, AppError>;
    async fn get_citation_edge(&self, id: i64) -> Result<Option<CitationEdge>, AppError>;
    async fn list_citations_for_item(&self, item_id: i64) -> Result<Vec<CitationEdge>, AppError>;
    async fn delete_citation_edge(&self, id: i64) -> Result<bool, AppError>;

    // Attachments
    async fn upload_attachment(
        &self,
        item_id: i64,
        name: &str,
        content: &[u8],
    ) -> Result<AttachmentUploadResult, AppError>;
    async fn download_attachment(&self, id: i64) -> Result<(PathBuf, Attachment), AppError>;
    async fn get_attachment(&self, id: i64) -> Result<Option<Attachment>, AppError>;
    async fn open_attachment(&self, id: i64) -> Result<(), AppError>;
    async fn list_attachments(&self, item_id: i64) -> Result<Vec<Attachment>, AppError>;
    async fn delete_attachment(&self, id: i64) -> Result<bool, AppError>;

    // Enrichment
    async fn preview_enrichment(
        &self,
        req: EnrichmentPreviewRequest,
    ) -> Result<EnrichResult, AppError>;
    async fn enrich_metadata(
        &self,
        req: EnrichMetadataRequest,
    ) -> Result<EnrichMetadataResult, AppError>;
    async fn apply_enrichment(
        &self,
        req: EnrichmentApplyRequest,
    ) -> Result<EnrichmentApplyResult, AppError>;
    async fn enrich_all(&self, provider: Option<&str>) -> Result<EnrichAllStats, AppError>;
    async fn enrichment_history(
        &self,
        item_id: i64,
        limit: usize,
    ) -> Result<Vec<EnrichmentReport>, AppError>;

    // Bibliographic Import & Export
    async fn import_content(&self, req: ImportContentRequest) -> Result<ImportResult, AppError>;
    async fn import_items(&self, req: ImportRequest) -> Result<ImportResult, AppError>;
    async fn export_items(&self, req: ExportRequest) -> Result<ExportResult, AppError>;
    async fn export_backup(&self) -> Result<Vec<u8>, AppError>;
    async fn cite_item(&self, req: CiteRequest) -> Result<CiteResult, AppError>;

    // Background Jobs
    async fn list_jobs(&self) -> Result<Vec<JobView>, AppError>;
    async fn get_job(&self, id: i64) -> Result<Option<JobView>, AppError>;
    async fn retry_job(&self, id: i64) -> Result<JobView, AppError>;
    fn start_job_worker(&self) -> watch::Sender<bool>;

    async fn create_saved_search(
        &self,
        name: &str,
        query: SearchQuery,
    ) -> Result<SavedSearch, AppError>;
    async fn list_saved_searches(&self) -> Result<Vec<SavedSearch>, AppError>;
    async fn delete_saved_search(&self, id: i64) -> Result<bool, AppError>;

    // Deduplication
    async fn find_duplicates(&self) -> Result<Vec<DedupCandidate>, AppError>;
    async fn list_duplicate_reviews(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<DuplicateReview>, AppError>;
    async fn preview_duplicate_reviews(
        &self,
        limit: usize,
    ) -> Result<Vec<DuplicateReview>, AppError>;
    async fn get_duplicate_review(&self, id: i64) -> Result<Option<DuplicateReview>, AppError>;
    async fn resolve_duplicate_review(
        &self,
        req: DuplicateResolutionRequest,
    ) -> Result<DuplicateResolutionResult, AppError>;
    async fn merge_items(
        &self,
        primary_id: i64,
        duplicate_id: i64,
    ) -> Result<LibraryItem, AppError>;
    async fn run_auto_dedup(&self) -> Result<DedupResult, AppError>;

    // File Review & Safe Rename
    async fn preview_filename_proposals(
        &self,
        req: FilenameProposalPreviewRequest,
    ) -> Result<FilenameProposalPreview, AppError>;
    async fn apply_filename_proposals(
        &self,
        req: FilenameProposalApplyRequest,
    ) -> Result<FilenameProposalApplyResult, AppError>;

    // Maintenance & Purge
    async fn recover_orphaned_blobs(&self, apply: bool) -> Result<BlobRecoveryReport, AppError>;
    async fn blob_gc(&self, apply: bool) -> Result<BlobGcResult, AppError>;
    async fn get_file_operation(
        &self,
        operation_id: &str,
    ) -> Result<Option<FileOperationStatus>, AppError>;
    async fn get_enrichment_providers(&self) -> Result<Vec<String>, AppError>;
    async fn purge(&self, confirm: bool) -> Result<PurgeReport, AppError>;
    async fn purge_all(&self) -> Result<PurgeReport, AppError>;
}

/// Concrete implementation of the Nib application service.
pub struct ServiceImpl {
    db: Arc<Mutex<Database>>,
    enricher: Arc<EnrichmentEngine>,
    config: Config,
    extract_options: ExtractOptions,
    index_runs: Arc<IndexRunRegistry>,
}

impl ServiceImpl {
    pub fn new(
        db: Database,
        enricher: EnrichmentEngine,
        config: Config,
        extract_options: Option<ExtractOptions>,
    ) -> Self {
        Self {
            db: Arc::new(Mutex::new(db)),
            enricher: Arc::new(enricher),
            config,
            extract_options: extract_options.unwrap_or_default(),
            index_runs: Arc::new(IndexRunRegistry::new()),
        }
    }

    /// Open production service from file path with environment configuration.
    pub fn open(db_path: &Path, config: Option<Config>) -> Result<Self, AppError> {
        let db = Database::open(db_path)?;
        let cfg = config.unwrap_or_default();
        let enricher = EnrichmentEngine::new(cfg.to_enrichment_config());
        Ok(Self::new(db, enricher, cfg, None))
    }

    /// Open read-only service without acquiring an exclusive flock.
    /// Ideal for read queries (search, list, show, stats) running concurrently with a server.
    pub fn open_readonly(db_path: &Path, config: Option<Config>) -> Result<Self, AppError> {
        let db = Database::open_readonly(db_path)?;
        let cfg = config.unwrap_or_default();
        let enricher = EnrichmentEngine::new(cfg.to_enrichment_config());
        Ok(Self::new(db, enricher, cfg, None))
    }

    /// Open transient in-memory service instance (ideal for tests and unit benchmarks).
    pub fn open_in_memory(config: Option<Config>) -> Result<Self, AppError> {
        let db = Database::open_in_memory()?;
        let cfg = config.unwrap_or_else(Config::in_memory);
        let enricher = EnrichmentEngine::new(cfg.to_enrichment_config());
        Ok(Self::new(db, enricher, cfg, None))
    }

    pub fn db(&self) -> Arc<Mutex<Database>> {
        Arc::clone(&self.db)
    }

    /// Acquire the write guard, refusing mutating work on a read-only handle.
    ///
    /// Read-only handles (`open_readonly`, no flock) must never perform
    /// writes: without the exclusive `nib.lock` flock two processes could
    /// interleave commits. In-memory handles are single-process test
    /// fixtures and are always writable.
    async fn write_db(&self) -> Result<tokio::sync::MutexGuard<'_, Database>, AppError> {
        {
            let db = self.db.lock().await;
            if !db.has_lock() && !db.is_memory() {
                return Err(AppError::Conflict(
                    "database opened read-only; mutating operation requires writer lock (nib.lock)"
                        .to_string(),
                ));
            }
        }
        Ok(self.db.lock().await)
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn enricher(&self) -> Arc<EnrichmentEngine> {
        Arc::clone(&self.enricher)
    }
}

#[async_trait]
impl Service for ServiceImpl {
    async fn health(&self) -> Result<HealthStatus, AppError> {
        let db_status = {
            let db = self.db.lock().await;
            let res: Result<i64, _> = db.conn().query_row("SELECT 1", [], |r| r.get(0));
            if res.is_ok() {
                "connected".to_string()
            } else {
                "error".to_string()
            }
        };

        let db_path = self.config.database_path.to_string_lossy().to_string();

        Ok(HealthStatus {
            status: "ready".to_string(),
            version: "1.0.0".to_string(),
            etl_reachable: true,
            enrichment_available: true,
            max_upload_bytes: self.config.max_request_bytes as i64,
            search_index_status: "ready".to_string(),
            database_info: DatabaseInfo {
                path: db_path,
                status: db_status,
            },
        })
    }

    async fn stats(&self) -> Result<StatsResult, AppError> {
        let db = self.db.lock().await;
        stats::get_stats(db.conn())
    }

    async fn database_revision(&self) -> Result<i64, AppError> {
        let db = self.db.lock().await;
        Ok(db
            .conn()
            .query_row("PRAGMA data_version", [], |row| row.get(0))?)
    }

    async fn ingest(&self, req: IngestRequest) -> Result<IngestResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        ingest::ingest_document(
            conn,
            &self.config.attachment_dir,
            &req,
            &self.extract_options,
            Some(Arc::clone(&self.enricher)),
        )
        .await
    }

    async fn analyze(&self, req: IngestRequest) -> Result<IngestResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        staged::analyze_document(
            conn,
            &self.config.attachment_dir,
            &req,
            &self.extract_options,
        )
    }

    async fn index_paths(
        &self,
        targets: &[PathBuf],
        options: IndexOptions,
    ) -> Result<IndexStats, AppError> {
        let pipeline = IndexPipeline::new(Some(Arc::clone(&self.enricher)));
        let mut db = self.write_db().await?;
        let attachment_dir = self.config.attachment_dir.clone();
        pipeline
            .run_pipeline(db.conn_mut(), &attachment_dir, targets, options, |_| {})
            .await
    }

    async fn start_index_run(
        &self,
        targets: Vec<PathBuf>,
        options: IndexOptions,
    ) -> Result<IndexRun, AppError> {
        if targets.is_empty() {
            return Err(AppError::InvalidInput("paths required".to_string()));
        }

        let handle = self.index_runs.create();
        let initial = handle.snapshot();
        let db = Arc::clone(&self.db);
        let attachment_dir = self.config.attachment_dir.clone();
        let enricher = Arc::clone(&self.enricher);

        tokio::spawn(async move {
            handle.mark_running();
            let pipeline = IndexPipeline::new(Some(enricher));
            let result: Result<Option<IndexStats>, AppError> = async {
                let (discovered, ignored) = discover_files(&targets)?;
                if handle.is_cancelled() {
                    return Ok(None);
                }

                let existing_hashes = {
                    let mut database = db.lock().await;
                    existing_document_hashes(database.conn_mut(), &discovered)?
                };

                let progress = |event| handle.update(event);
                let cancelled = || handle.is_cancelled();
                let callbacks = indexing_pipeline::IndexCallbacks {
                    progress: &progress,
                    is_cancelled: &cancelled,
                };
                let Some(mut prepared) = pipeline
                    .prepare_discovered(
                        discovered,
                        ignored,
                        &existing_hashes,
                        &options,
                        callbacks.progress,
                        callbacks.is_cancelled,
                    )
                    .await?
                else {
                    return Ok(None);
                };

                let batch_size = if options.batch_size == 0 {
                    500
                } else {
                    options.batch_size
                };
                for chunk in prepared.items.chunks(batch_size) {
                    if handle.is_cancelled() {
                        return Ok(None);
                    }
                    let wrote = {
                        let mut database = db.lock().await;
                        pipeline.persist_batch(
                            database.conn_mut(),
                            &attachment_dir,
                            chunk,
                            &options,
                            &mut prepared.stats,
                            &callbacks,
                        )?
                    };
                    if !wrote {
                        return Ok(None);
                    }
                }

                Ok(Some(prepared.stats))
            }
            .await;

            match result {
                Ok(Some(_stats)) if handle.is_cancelled() => handle.cancel(),
                Ok(Some(stats)) => handle.finish(stats),
                Ok(None) => handle.cancel(),
                Err(error) => handle.fail(error.to_string()),
            }
        });

        Ok(initial)
    }

    async fn get_index_run(&self, id: u64) -> Result<Option<IndexRun>, AppError> {
        Ok(self.index_runs.get(id).map(|run| run.snapshot()))
    }

    async fn cancel_index_run(&self, id: u64) -> Result<IndexRun, AppError> {
        let run = self
            .index_runs
            .get(id)
            .ok_or_else(|| AppError::NotFound(format!("index run {id}")))?;
        run.request_cancel();
        Ok(run.snapshot())
    }

    async fn queue_chunking(&self, item_id: i64) -> Result<Option<JobView>, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        staged::queue_chunking(conn, item_id)
    }

    async fn chunk_item(&self, item_id: i64) -> Result<ChunkResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        staged::chunk_item(
            conn,
            &self.config.attachment_dir,
            item_id,
            &self.extract_options,
        )
    }

    async fn get_processing_state(
        &self,
        item_id: i64,
    ) -> Result<Option<ProcessingState>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        staged::get_processing_state(conn, item_id)
    }

    async fn list_item_chunks(
        &self,
        item_id: i64,
        after: i64,
        limit: usize,
    ) -> Result<ChunkPage, AppError> {
        let db = self.db.lock().await;
        staged::list_item_chunks(db.conn(), item_id, after, limit)
    }

    async fn get_chunk(&self, id: i64) -> Result<Option<Chunk>, AppError> {
        let db = self.db.lock().await;
        staged::get_chunk(db.conn(), id)
    }

    async fn list_processing_states(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ProcessingState>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        staged::list_processing_states(conn, status, limit)
    }

    async fn search(&self, req: SearchQuery) -> Result<SearchResult, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        search::search(conn, req, self.config.search_candidate_limit)
    }

    async fn rebuild_fts(&self) -> Result<(), AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        search::rebuild_fts(conn)
    }

    async fn query_items(&self, query: LibraryQuery) -> Result<LibraryPage, AppError> {
        let db = self.db.lock().await;
        library::query_items(db.conn(), query)
    }

    async fn get_schema(&self) -> Result<SchemaDescriptor, AppError> {
        Ok(SchemaDescriptor {
            version: 1,
            item_types: stencils::item_type_descriptors(),
            creator_roles: vec![
                "author".to_string(),
                "editor".to_string(),
                "translator".to_string(),
                "compiler".to_string(),
                "corporate".to_string(),
            ],
            canonical_provider: "openalex".to_string(),
        })
    }

    async fn get_item(&self, id: i64) -> Result<Option<LibraryItem>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        library::get_item(conn, id)
    }

    async fn list_items(&self, page: Pagination) -> Result<Vec<LibraryItem>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        library::list_items(conn, page)
    }

    async fn list_items_page(&self, after_id: i64, limit: usize) -> Result<ItemPage, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        library::list_items_page(conn, after_id, limit)
    }

    async fn create_item(&self, input: LibraryItemInput) -> Result<LibraryItem, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        library::create_item(conn, input)
    }

    async fn update_item_versioned(
        &self,
        id: i64,
        input: LibraryItemInput,
        expected_version: Option<i64>,
    ) -> Result<LibraryItem, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        library::update_item_versioned(conn, id, input, expected_version)
    }

    async fn trash_item(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        library::trash_item(db.conn_mut(), id)
    }

    async fn restore_item(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        library::restore_item(db.conn_mut(), id)
    }

    async fn list_trashed_items(&self) -> Result<Vec<LibraryItem>, AppError> {
        let db = self.db.lock().await;
        library::list_trashed_items(db.conn())
    }

    async fn delete_item(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        library::delete_item(conn, id)
    }

    async fn get_item_metadata(&self, id: i64) -> Result<CanonicalMetadata, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        library::get_item_metadata(conn, id)
    }

    async fn update_item_metadata(
        &self,
        id: i64,
        meta: &CanonicalMetadata,
        expected_version: Option<i64>,
    ) -> Result<(LibraryItem, CanonicalMetadata), AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        library::update_item_metadata(conn, id, meta, expected_version)
    }

    async fn create_collection(&self, input: CollectionInput) -> Result<Collection, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        collections::create_collection(conn, input)
    }

    async fn list_collections(&self) -> Result<Vec<Collection>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        collections::list_collections(conn)
    }

    async fn get_collection(&self, id: i64) -> Result<Option<Collection>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        collections::get_collection(conn, id)
    }

    async fn delete_collection(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        collections::delete_collection(conn, id)
    }

    async fn add_item_to_collection(
        &self,
        item_id: i64,
        collection_id: i64,
    ) -> Result<(), AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        collections::add_item_to_collection(conn, item_id, collection_id)
    }

    async fn remove_item_from_collection(
        &self,
        item_id: i64,
        collection_id: i64,
    ) -> Result<(), AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        collections::remove_item_from_collection(conn, item_id, collection_id)
    }

    async fn list_item_collections(&self, item_id: i64) -> Result<Vec<Collection>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        collections::list_item_collections(conn, item_id)
    }

    async fn create_tag(&self, name: &str) -> Result<Tag, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        tags::create_tag(conn, name)
    }

    async fn list_tags(&self) -> Result<Vec<Tag>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        tags::list_tags(conn)
    }

    async fn delete_tag(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        tags::delete_tag(conn, id)
    }

    async fn add_tag_to_item(&self, item_id: i64, tag_id: i64) -> Result<(), AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        tags::add_tag_to_item(conn, item_id, tag_id)
    }

    async fn remove_tag_from_item(&self, item_id: i64, tag_id: i64) -> Result<(), AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        tags::remove_tag_from_item(conn, item_id, tag_id)
    }

    async fn list_item_tags(&self, item_id: i64) -> Result<Vec<Tag>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        tags::list_item_tags(conn, item_id)
    }

    async fn create_note(&self, input: NoteInput) -> Result<Note, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        notes::create_note(conn, input)
    }

    async fn get_note(&self, id: i64) -> Result<Option<Note>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        notes::get_note(conn, id)
    }

    async fn list_notes_for_item(&self, item_id: i64) -> Result<Vec<Note>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        notes::list_notes_for_item(conn, item_id)
    }

    async fn update_note(&self, id: i64, content: &str) -> Result<Note, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        notes::update_note(conn, id, content)
    }

    async fn delete_note(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        notes::delete_note(conn, id)
    }

    async fn create_annotation(&self, input: AnnotationInput) -> Result<Annotation, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        annotations::create_annotation(conn, input)
    }

    async fn get_annotation(&self, id: i64) -> Result<Option<Annotation>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        annotations::get_annotation(conn, id)
    }

    async fn list_annotations_for_item(&self, item_id: i64) -> Result<Vec<Annotation>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        annotations::list_annotations_for_item(conn, item_id)
    }

    async fn delete_annotation(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        annotations::delete_annotation(conn, id)
    }

    async fn create_citation_edge(
        &self,
        citing_id: i64,
        cited_id: i64,
    ) -> Result<CitationEdge, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        citations::create_citation_edge(conn, citing_id, cited_id)
    }

    async fn get_citation_edge(&self, id: i64) -> Result<Option<CitationEdge>, AppError> {
        let db = self.db.lock().await;
        citations::get_citation_edge(db.conn(), id)
    }

    async fn list_citations_for_item(&self, item_id: i64) -> Result<Vec<CitationEdge>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        citations::list_citations_for_item(conn, item_id)
    }

    async fn delete_citation_edge(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        citations::delete_citation_edge(conn, id)
    }

    async fn upload_attachment(
        &self,
        item_id: i64,
        name: &str,
        content: &[u8],
    ) -> Result<AttachmentUploadResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        attachments::upload_attachment(conn, &self.config.attachment_dir, item_id, name, content)
    }

    async fn download_attachment(&self, id: i64) -> Result<(PathBuf, Attachment), AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        attachments::attachment_file_path(conn, &self.config.attachment_dir, id)
    }

    async fn get_attachment(&self, id: i64) -> Result<Option<Attachment>, AppError> {
        let db = self.db.lock().await;
        attachments::get_attachment(db.conn(), id)
    }

    async fn open_attachment(&self, id: i64) -> Result<(), AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        attachments::open_attachment(conn, &self.config.attachment_dir, id)
    }

    async fn list_attachments(&self, item_id: i64) -> Result<Vec<Attachment>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        attachments::list_attachments(conn, item_id)
    }

    async fn delete_attachment(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        attachments::delete_attachment(conn, &self.config.attachment_dir, id)
    }

    async fn preview_enrichment(
        &self,
        req: EnrichmentPreviewRequest,
    ) -> Result<EnrichResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        enrichment::preview_enrichment(conn, &self.enricher, req).await
    }

    async fn enrich_metadata(
        &self,
        req: EnrichMetadataRequest,
    ) -> Result<EnrichMetadataResult, AppError> {
        enrichment::enrich_metadata(&self.enricher, req).await
    }

    async fn apply_enrichment(
        &self,
        req: EnrichmentApplyRequest,
    ) -> Result<EnrichmentApplyResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        enrichment::apply_enrichment(conn, req)
    }

    async fn enrich_all(&self, provider: Option<&str>) -> Result<EnrichAllStats, AppError> {
        let items = {
            let db = self.db.lock().await;
            library::list_items(
                db.conn(),
                library::Pagination {
                    limit: 50_000,
                    offset: 0,
                },
            )?
        };
        let candidates = enrichment::enrich_all(items, Arc::clone(&self.enricher), provider).await;
        let mut db = self.write_db().await?;
        enrichment::apply_enrich_all(db.conn_mut(), candidates)
    }

    async fn enrichment_history(
        &self,
        item_id: i64,
        limit: usize,
    ) -> Result<Vec<EnrichmentReport>, AppError> {
        let db = self.db.lock().await;
        enrichment::enrichment_history(db.conn(), item_id, limit)
    }

    async fn import_content(&self, req: ImportContentRequest) -> Result<ImportResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        import::import_content(conn, req)
    }

    async fn import_items(&self, req: ImportRequest) -> Result<ImportResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        import::import_items(conn, req)
    }

    async fn export_items(&self, req: ExportRequest) -> Result<ExportResult, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        export::export_items(conn, &self.config.attachment_dir, req)
    }

    async fn export_backup(&self) -> Result<Vec<u8>, AppError> {
        let db = self.db.lock().await;
        backup::create_archive(db.conn(), &self.config.attachment_dir)
    }

    async fn cite_item(&self, req: CiteRequest) -> Result<CiteResult, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        export::cite_item(conn, req)
    }

    async fn list_jobs(&self) -> Result<Vec<JobView>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        jobs::list_jobs(conn)
    }

    async fn get_job(&self, id: i64) -> Result<Option<JobView>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        jobs::get_job(conn, id)
    }

    async fn retry_job(&self, id: i64) -> Result<JobView, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        jobs::retry_job(conn, id)
    }

    fn start_job_worker(&self) -> watch::Sender<bool> {
        jobs::start_job_worker(
            Arc::clone(&self.db),
            self.extract_options.clone(),
            self.config.attachment_dir.clone(),
        )
    }

    async fn create_saved_search(
        &self,
        name: &str,
        query: SearchQuery,
    ) -> Result<SavedSearch, AppError> {
        let mut db = self.write_db().await?;
        saved_searches::create_saved_search(db.conn_mut(), name, query)
    }

    async fn list_saved_searches(&self) -> Result<Vec<SavedSearch>, AppError> {
        let db = self.db.lock().await;
        saved_searches::list_saved_searches(db.conn())
    }

    async fn delete_saved_search(&self, id: i64) -> Result<bool, AppError> {
        let mut db = self.write_db().await?;
        saved_searches::delete_saved_search(db.conn_mut(), id)
    }

    async fn find_duplicates(&self) -> Result<Vec<DedupCandidate>, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        dedup::find_duplicates(conn)
    }

    async fn list_duplicate_reviews(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<DuplicateReview>, AppError> {
        let db = self.db.lock().await;
        dedup::list_duplicate_reviews(db.conn(), status, limit)
    }

    async fn preview_duplicate_reviews(
        &self,
        limit: usize,
    ) -> Result<Vec<DuplicateReview>, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        dedup::preview_duplicate_reviews(conn, limit)
    }

    async fn get_duplicate_review(&self, id: i64) -> Result<Option<DuplicateReview>, AppError> {
        let db = self.db.lock().await;
        dedup::get_duplicate_review(db.conn(), id)
    }

    async fn resolve_duplicate_review(
        &self,
        req: DuplicateResolutionRequest,
    ) -> Result<DuplicateResolutionResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        dedup::resolve_duplicate_review(conn, req)
    }

    async fn merge_items(
        &self,
        primary_id: i64,
        duplicate_id: i64,
    ) -> Result<LibraryItem, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        dedup::merge_items(conn, primary_id, duplicate_id)
    }

    async fn run_auto_dedup(&self) -> Result<DedupResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        dedup::run_auto_dedup(conn)
    }

    async fn preview_filename_proposals(
        &self,
        req: FilenameProposalPreviewRequest,
    ) -> Result<FilenameProposalPreview, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        file_review::preview_filename_proposals(conn, req)
    }

    async fn apply_filename_proposals(
        &self,
        req: FilenameProposalApplyRequest,
    ) -> Result<FilenameProposalApplyResult, AppError> {
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        file_review::apply_filename_proposals(conn, req)
    }

    async fn recover_orphaned_blobs(&self, apply: bool) -> Result<BlobRecoveryReport, AppError> {
        let db = self.db.lock().await;
        let conn = db.conn();
        attachments::recover_orphaned_blobs(conn, &self.config.attachment_dir, apply)
    }

    async fn blob_gc(&self, apply: bool) -> Result<BlobGcResult, AppError> {
        let preview = self.recover_orphaned_blobs(false).await?;
        let reclaimed_bytes = preview
            .candidates
            .iter()
            .filter_map(|path| std::fs::metadata(path).ok().map(|meta| meta.len()))
            .sum();
        let applied = if apply {
            self.recover_orphaned_blobs(true).await?.applied
        } else {
            false
        };
        Ok(BlobGcResult {
            scanned: preview.candidates.len(),
            unreferenced: preview.candidates.len(),
            reclaimed_bytes,
            applied,
        })
    }

    async fn get_file_operation(
        &self,
        operation_id: &str,
    ) -> Result<Option<FileOperationStatus>, AppError> {
        let db = self.db.lock().await;
        file_review::get_file_operation(db.conn(), operation_id)
    }

    async fn get_enrichment_providers(&self) -> Result<Vec<String>, AppError> {
        Ok(nib_enrich::supported_providers()
            .into_iter()
            .map(ToString::to_string)
            .collect())
    }

    async fn purge(&self, confirm: bool) -> Result<PurgeReport, AppError> {
        if !confirm {
            return Err(AppError::ConfirmationRequired);
        }
        self.purge_all().await
    }

    async fn purge_all(&self) -> Result<PurgeReport, AppError> {
        if self.index_runs.has_active() {
            return Err(AppError::Conflict(
                "cannot purge while background indexing is active".to_string(),
            ));
        }
        let mut db = self.write_db().await?;
        let conn = db.conn_mut();
        purge::purge_all(conn, Some(&self.config.attachment_dir))
    }
}
