use serde::{Deserialize, Serialize};
use std::fmt;
use toth_etl::metadata::CanonicalMetadata;
use toth_etl::ExtractedChunk;

/// Represents a document record stored in the database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentRecord {
    pub id: i64,
    pub sha256: String,
    pub original_path: String,
    pub current_path: String,
    pub archived: bool,
}

/// Represents a canonical bibliographic item in the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryItemRecord {
    pub id: i64,
    pub sha256: Option<String>,
    pub document_type: String,
    pub title: String,
    pub authors_json: Option<String>,
    pub year: Option<i64>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub arxiv_id: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub abstract_text: Option<String>,
    pub journal: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
    pub url: Option<String>,
    pub tags: String,
    pub starred: bool,
    pub version: i64,
    pub canonical_json: Option<String>,
    pub provenance_json: String,
    pub field_locks_json: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Default for LibraryItemRecord {
    fn default() -> Self {
        Self {
            id: 0,
            sha256: None,
            document_type: "document".to_string(),
            title: String::new(),
            authors_json: None,
            year: None,
            doi: None,
            isbn: None,
            arxiv_id: None,
            pmid: None,
            pmcid: None,
            abstract_text: None,
            journal: None,
            volume: None,
            issue: None,
            pages: None,
            publisher: None,
            url: None,
            tags: String::new(),
            starred: false,
            version: 1,
            canonical_json: None,
            provenance_json: "{}".to_string(),
            field_locks_json: "{}".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
}

/// Represents a user-defined collection for grouping library items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionRecord {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub parent_id: Option<i64>,
    pub created_at: String,
}

/// Represents a tag that can be attached to library items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagRecord {
    pub id: i64,
    pub name: String,
    pub created_at: String,
}

/// Represents a user note attached to a library item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteRecord {
    pub id: i64,
    pub item_id: i64,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Represents an annotation (highlight, comment, bounding box) on a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationRecord {
    pub id: i64,
    pub item_id: i64,
    pub page: Option<i64>,
    pub highlight: Option<String>,
    pub comment: Option<String>,
    pub bbox_json: Option<String>,
    pub created_at: String,
}

/// Represents a citation relationship between two library items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitationEdgeRecord {
    pub id: i64,
    pub citing_item_id: i64,
    pub cited_item_id: i64,
    pub created_at: String,
}

/// Represents an attachment file linked to a document and optionally to a library item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentRecord {
    pub id: i64,
    pub document_id: i64,
    pub path: String,
    pub mime_type: Option<String>,
    pub size: i64,
    pub sha256: String,
    pub item_id: Option<i64>,
    pub blob_path: Option<String>,
}

/// Input payload to create or attach a new file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentInput {
    pub document_id: i64,
    pub path: String,
    pub mime_type: Option<String>,
    pub size: i64,
    pub sha256: String,
    pub item_id: Option<i64>,
    pub blob_path: Option<String>,
}

/// Represents an unreferenced/orphaned CAS blob on the filesystem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanedBlob {
    pub blob_path: String,
    pub sha256: String,
    pub size: i64,
}

/// Lifecycle status for asynchronous background jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    Running,
    Done,
    Failed,
}

impl JobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "running" => Self::Running,
            "done" | "completed" => Self::Done,
            "failed" | "error" => Self::Failed,
            _ => Self::Pending,
        }
    }
}

impl fmt::Display for JobStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Represents an asynchronous background processing job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRecord {
    pub id: i64,
    pub item_id: Option<i64>,
    pub kind: String,
    pub status: JobStatus,
    pub payload_json: Option<String>,
    pub result_json: Option<String>,
    pub error: Option<String>,
    pub attempts: i64,
    pub priority: i64,
    pub not_before: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub lease_until: Option<String>,
    pub heartbeat_at: Option<String>,
}

/// Input parameters for creating a new job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobInput {
    pub item_id: Option<i64>,
    pub kind: String,
    pub status: Option<JobStatus>,
    pub payload_json: Option<String>,
    pub result_json: Option<String>,
    pub error: Option<String>,
    pub attempts: i64,
    pub priority: i64,
    pub not_before: Option<String>,
    pub lease_until: Option<String>,
    pub heartbeat_at: Option<String>,
}

impl Default for JobInput {
    fn default() -> Self {
        Self {
            item_id: None,
            kind: String::new(),
            status: Some(JobStatus::Pending),
            payload_json: None,
            result_json: None,
            error: None,
            attempts: 0,
            priority: 0,
            not_before: None,
            lease_until: None,
            heartbeat_at: None,
        }
    }
}

/// Stored query for saved search functionality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSearchRecord {
    pub id: i64,
    pub name: String,
    pub query_json: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Audit trail of an external bibliographic enrichment execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnrichmentRunRecord {
    pub id: i64,
    pub item_id: i64,
    pub provider: String,
    pub mode: String,
    pub status: String,
    pub before_json: String,
    pub candidate_json: String,
    pub report_json: String,
    pub applied_json: Option<String>,
    pub created_at: String,
    pub applied_at: Option<String>,
}

/// Duplicate candidate detected at the SQL storage level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicatePairRecord {
    pub item_a_id: i64,
    pub item_b_id: i64,
    pub reason: String,
}

/// Review record for resolving duplicate library items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateReviewRecord {
    pub id: i64,
    pub left_item_id: i64,
    pub right_item_id: i64,
    pub left_version: i64,
    pub right_version: i64,
    pub left_sha256: Option<String>,
    pub right_sha256: Option<String>,
    pub match_reason: String,
    pub status: String,
    pub decision: Option<String>,
    pub resolution_json: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// External filesystem file tracked by the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalFileRecord {
    pub id: i64,
    pub document_id: i64,
    pub item_id: i64,
    pub role: String,
    pub original_path: String,
    pub current_path: String,
    pub sha256: String,
    pub size: i64,
    pub mtime_ns: i64,
    pub path_version: i64,
    pub state: String,
    pub updated_at: String,
}

impl Default for ExternalFileRecord {
    fn default() -> Self {
        Self {
            id: 0,
            document_id: 0,
            item_id: 0,
            role: "document_source".to_string(),
            original_path: String::new(),
            current_path: String::new(),
            sha256: String::new(),
            size: 0,
            mtime_ns: 0,
            path_version: 1,
            state: "active".to_string(),
            updated_at: String::new(),
        }
    }
}

/// Suggested rename proposal for an external file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilenameProposalRecord {
    pub id: i64,
    pub external_file_id: i64,
    pub item_id: i64,
    pub current_path: String,
    pub proposed_name: String,
    pub proposed_path: String,
    pub metadata_fingerprint: String,
    pub expected_sha256: String,
    pub expected_size: i64,
    pub expected_path_version: i64,
    pub status: String,
    pub reason: String,
    pub created_at: String,
    pub applied_at: Option<String>,
    pub error: Option<String>,
}

/// Journal entry tracking a 2-phase filesystem operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileOperationJournalRecord {
    pub id: i64,
    pub operation_id: String,
    pub kind: String,
    pub external_file_id: Option<i64>,
    pub proposal_id: Option<i64>,
    pub review_id: Option<i64>,
    pub item_id: Option<i64>,
    pub source_path: String,
    pub target_path: String,
    pub expected_sha256: String,
    pub expected_size: i64,
    pub expected_path_version: i64,
    pub phase: String,
    pub error: Option<String>,
    pub updated_at: String,
}

/// Field selector for ordering library queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortField {
    #[default]
    Id,
    Title,
    Author,
    Year,
    DocumentType,
    Journal,
    Publisher,
    CreatedAt,
    UpdatedAt,
}

impl SortField {
    pub fn sql_expression(&self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Title => "LOWER(COALESCE(title, ''))",
            Self::Author => "LOWER(COALESCE(json_extract(authors_json, '$[0]'), ''))",
            Self::Year => "year",
            Self::DocumentType => "LOWER(COALESCE(document_type, ''))",
            Self::Journal => "LOWER(COALESCE(journal, ''))",
            Self::Publisher => "LOWER(COALESCE(publisher, ''))",
            Self::CreatedAt => "created_at",
            Self::UpdatedAt => "updated_at",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "title" => Self::Title,
            "author" => Self::Author,
            "year" => Self::Year,
            "document_type" | "type" => Self::DocumentType,
            "journal" => Self::Journal,
            "publisher" => Self::Publisher,
            "created_at" => Self::CreatedAt,
            "updated_at" => Self::UpdatedAt,
            _ => Self::Id,
        }
    }
}

/// Sort direction for library queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[default]
    Asc,
    Desc,
}

impl SortOrder {
    pub fn sql_direction(&self) -> &'static str {
        match self {
            Self::Asc => "ASC",
            Self::Desc => "DESC",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("desc") {
            Self::Desc
        } else {
            Self::Asc
        }
    }
}

/// Keyset pagination cursor for stable, O(1) paging over large libraries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryQueryCursor {
    pub string_value: Option<String>,
    pub int_value: Option<i64>,
    pub year_null: bool,
    pub id: i64,
}

/// Filter and sort criteria for querying library items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryQuery {
    pub limit: usize,
    pub sort: SortField,
    pub order: SortOrder,
    pub document_type: Option<String>,
    pub author: Option<String>,
    pub year_min: Option<i64>,
    pub year_max: Option<i64>,
    pub tag: Option<String>,
    pub collection_id: Option<i64>,
    pub starred: Option<bool>,
    pub cursor: Option<LibraryQueryCursor>,
}

impl Default for LibraryQuery {
    fn default() -> Self {
        Self {
            limit: 50,
            sort: SortField::Id,
            order: SortOrder::Asc,
            document_type: None,
            author: None,
            year_min: None,
            year_max: None,
            tag: None,
            collection_id: None,
            starred: None,
            cursor: None,
        }
    }
}

/// A paginated result set of library items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryPage {
    pub items: Vec<LibraryItemRecord>,
    pub has_more: bool,
    pub next_cursor: Option<LibraryQueryCursor>,
    #[serde(default)]
    pub total_count: usize,
}

/// Input parameters for complete document ingestion transaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistIngestInput {
    pub sha256: String,
    pub original_path: String,
    pub current_path: String,
    pub canonical_metadata: CanonicalMetadata,
    pub provenance_json: Option<String>,
    pub extractor_version: String,
    pub source_hash: String,
    pub document_type: String,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub arxiv_id: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub abstract_text: Option<String>,
    pub journal: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
    pub url: Option<String>,
    pub starred: bool,
    pub tags: Vec<String>,
    pub attachment_path: String,
    pub attachment_mime: Option<String>,
    pub attachment_size: i64,
    pub attachment_blob_path: Option<String>,
    pub chunks: Vec<ExtractedChunk>,
    pub external: bool,
    pub external_mtime_ns: i64,
}

/// Result of a persist ingest operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistIngestResult {
    pub document: DocumentRecord,
    pub revision: Option<RevisionRecord>,
    pub item: LibraryItemRecord,
    pub attachment: Option<AttachmentRecord>,
    pub duplicate: bool,
}

/// Input parameters for staged analysis ingest (chunks generated later).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistAnalysisInput {
    pub ingest: PersistIngestInput,
}

/// Input parameters for persisting extracted chunks for an existing item/doc.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistChunksInput {
    pub document_id: i64,
    pub item_id: i64,
    pub extractor_version: String,
    pub source_hash: String,
    pub chunks: Vec<ExtractedChunk>,
}

/// Input parameters for attaching an additional file to an existing item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistAttachmentInput {
    pub item_id: i64,
    pub sha256: String,
    pub original_path: String,
    pub current_path: String,
    pub extractor_version: String,
    pub source_hash: String,
    pub path: String,
    pub mime_type: Option<String>,
    pub size: i64,
    pub blob_path: Option<String>,
    pub chunks: Vec<ExtractedChunk>,
}

/// Result of attaching a file to an existing library item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistAttachmentResult {
    pub document: DocumentRecord,
    pub revision: Option<RevisionRecord>,
    pub attachment: AttachmentRecord,
    pub duplicate: bool,
}

/// Staged document processing state record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessingStateRecord {
    pub document_id: i64,
    pub item_id: i64,
    pub metadata_status: String,
    pub chunk_status: String,
    pub chunk_error: Option<String>,
    pub updated_at: String,
}

/// Document revision record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionRecord {
    pub id: i64,
    pub document_id: i64,
    pub extractor_version: String,
    pub source_hash: String,
    pub active: bool,
}

/// Extracted text chunk record stored in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkRecord {
    pub id: i64,
    pub revision_id: i64,
    pub ordinal: i64,
    pub text: String,
    pub section: Option<String>,
    pub kind: String,
}

/// Full-text search match on a library item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResult {
    pub item_id: i64,
    pub title: String,
    pub authors: String,
    pub snippet: Option<String>,
    pub score: f64,
}

/// Full-text search match on a document chunk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkSearchResult {
    pub chunk_id: i64,
    pub revision_id: i64,
    pub document_id: i64,
    pub section: Option<String>,
    pub snippet: String,
    pub score: f64,
}

/// Statistics and blob list returned by a complete library purge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PurgeResult {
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
    pub managed_blobs: Vec<OrphanedBlob>,
}
