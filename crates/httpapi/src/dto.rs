use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use nib_app::*;
pub use nib_etl::metadata::CanonicalMetadata;

/// Standard Error Response
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorResponse {
    pub error: String,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub errors: Vec<FieldErrorDTO>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FieldErrorDTO {
    pub field: String,
    pub message: String,
}

/// Health Response DTO
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HealthResponseDTO {
    pub status: String,
    pub version: String,
    pub etl_reachable: bool,
    pub enrichment_available: bool,
    pub max_upload_bytes: i64,
    pub search_index_status: String,
    pub database_info: DatabaseInfoDTO,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DatabaseInfoDTO {
    pub path: String,
    pub status: String,
}

/// Ingest DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct IngestPathRequestDTO {
    pub path: Option<String>,
    pub name: Option<String>,
    /// JSON clients send the same base64 representation used by Go's []byte.
    pub content: Option<String>,
    #[serde(default)]
    pub external: bool,
    #[serde(default)]
    pub no_enrich: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IngestResponseDTO {
    pub status: String,
    pub job_id: i64,
    pub document_id: i64,
    pub item_id: i64,
    pub sha256: String,
    pub title: String,
    pub warnings: Vec<String>,
    pub duplicates: bool,
    pub chunk_count: usize,
    pub section_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata_status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunk_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct IndexPathsRequestDTO {
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub copy: bool,
    #[serde(default)]
    pub no_enrich: bool,
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub batch_size: Option<usize>,
    #[serde(default)]
    pub concurrency: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IndexStatsDTO {
    pub total_discovered: usize,
    pub indexed_documents: usize,
    pub skipped_documents: usize,
    pub ignored_files: usize,
    pub indexed_chunks: usize,
    pub errors: Vec<String>,
}

impl From<IndexStats> for IndexStatsDTO {
    fn from(stats: IndexStats) -> Self {
        Self {
            total_discovered: stats.total_discovered,
            indexed_documents: stats.indexed_documents,
            skipped_documents: stats.skipped_documents,
            ignored_files: stats.ignored_files,
            indexed_chunks: stats.indexed_chunks,
            errors: stats.errors,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IndexRunDTO {
    pub id: u64,
    pub status: String,
    pub phase: String,
    pub current_path: Option<String>,
    pub total_discovered: usize,
    pub processed_documents: usize,
    pub indexed_documents: usize,
    pub skipped_documents: usize,
    pub ignored_files: usize,
    pub indexed_chunks: usize,
    pub errors: Vec<String>,
    pub events: Vec<String>,
}

impl From<IndexRun> for IndexRunDTO {
    fn from(run: IndexRun) -> Self {
        Self {
            id: run.id,
            status: run.status,
            phase: run.phase,
            current_path: run.current_path,
            total_discovered: run.total_discovered,
            processed_documents: run.processed_documents,
            indexed_documents: run.indexed_documents,
            skipped_documents: run.skipped_documents,
            ignored_files: run.ignored_files,
            indexed_chunks: run.indexed_chunks,
            errors: run.errors,
            events: run.events,
        }
    }
}

/// Search DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct SearchFilterDTO {
    pub collection_id: Option<i64>,
    pub tag: Option<String>,
    pub document_type: Option<String>,
    pub starred: Option<bool>,
    pub author: Option<String>,
    pub year_min: Option<i64>,
    pub year_max: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct SearchPageDTO {
    pub limit: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct SearchQueryDTO {
    pub query: String,
    pub scope: Option<String>,
    #[serde(default)]
    pub filter: Option<SearchFilterDTO>,
    #[serde(default)]
    pub page: Option<SearchPageDTO>,
    // Flat fields remain accepted for compatibility with the original API.
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    pub authors: Option<String>,
    pub year_min: Option<i64>,
    pub year_max: Option<i64>,
    pub document_type: Option<String>,
    pub tag: Option<String>,
    pub collection_id: Option<i64>,
    pub starred: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SearchHitDTO {
    pub item_id: i64,
    pub title: String,
    pub authors: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    pub score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SearchResultDTO {
    pub query: String,
    pub total: usize,
    pub hits: Vec<SearchHitDTO>,
}

/// Item DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ItemDTO {
    pub id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    pub document_type: String,
    pub title: String,
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arxiv_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pmid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pmcid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub journal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub starred: bool,
    pub tags: Vec<String>,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct ItemInputDTO {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default)]
    pub document_type: Option<String>,
    pub title: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arxiv_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pmid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pmcid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub journal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default)]
    pub starred: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ItemPageDTO {
    pub items: Vec<ItemDTO>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_after: Option<i64>,
    pub has_more: bool,
    #[serde(default)]
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LibraryPageDTO {
    pub items: Vec<ItemDTO>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub has_more: bool,
    #[serde(default)]
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct LibraryQueryParams {
    pub limit: Option<usize>,
    pub after: Option<i64>,
    pub cursor: Option<String>,
    pub sort: Option<String>,
    pub direction: Option<String>,
    pub doc_type: Option<String>,
    pub author: Option<String>,
    pub year_min: Option<i64>,
    pub year_max: Option<i64>,
    pub tag: Option<String>,
    pub collection_id: Option<i64>,
    pub starred: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MetadataUpdatePayload {
    Wrapped {
        metadata: CanonicalMetadata,
        #[serde(default)]
        expected_version: Option<i64>,
    },
    Direct(CanonicalMetadata),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataUpdateResponseDTO {
    pub item: ItemDTO,
    pub metadata: CanonicalMetadata,
}

/// Attachment DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AttachmentDTO {
    pub id: i64,
    pub document_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<i64>,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    pub size: i64,
    pub sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blob_path: Option<String>,
}

/// Processing DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProcessingStateDTO {
    pub document_id: i64,
    pub item_id: i64,
    pub metadata_status: String,
    pub chunk_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunk_error: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ChunkResultDTO {
    pub item_id: i64,
    pub chunk_count: usize,
    pub section_count: usize,
    pub warnings: Vec<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ChunkDTO {
    pub id: i64,
    pub document_id: i64,
    pub item_id: i64,
    pub revision_id: i64,
    pub ordinal: i64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ChunkPageDTO {
    pub chunks: Vec<ChunkDTO>,
    pub has_more: bool,
    pub next_after: i64,
}

/// Collection DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CollectionDTO {
    pub id: i64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct CollectionInputDTO {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<i64>,
}

/// Tag DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TagDTO {
    pub id: i64,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct TagInputDTO {
    pub name: String,
}

/// Note DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NoteDTO {
    pub id: i64,
    pub item_id: i64,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct NoteInputDTO {
    pub item_id: i64,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct NoteUpdateDTO {
    pub content: String,
}

/// Annotation DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AnnotationDTO {
    pub id: i64,
    pub item_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct AnnotationInputDTO {
    pub item_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox_json: Option<String>,
}

/// Citation DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CitationEdgeDTO {
    pub id: i64,
    pub citing_item_id: i64,
    pub cited_item_id: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct CitationInputDTO {
    pub citing_item_id: i64,
    pub cited_item_id: i64,
}

/// Job DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobDTO {
    pub id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<i64>,
    pub kind: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_json: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_json: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub attempts: i64,
    pub priority: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// Dedup DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DedupCandidateDTO {
    pub primary_item: ItemDTO,
    pub duplicate_item: ItemDTO,
    pub match_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DedupResultDTO {
    pub merged_count: i64,
    pub merged_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct MergeRequestDTO {
    pub primary_item_id: i64,
    pub duplicate_item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DuplicateReviewListResponseDTO {
    pub reviews: Vec<serde_json::Value>,
}

/// Import / Export / Cite DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct ImportRequestDTO {
    pub format: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub records: Vec<ItemInputDTO>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportResponseDTO {
    pub imported_count: i64,
    pub errors: Vec<String>,
    pub diagnostics: Vec<ImportDiagnosticDTO>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImportDiagnosticDTO {
    pub record: usize,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct ExportRequestDTO {
    pub format: String,
    #[serde(default)]
    pub item_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExportResponseDTO {
    pub format: String,
    pub content: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct CiteRequestDTO {
    pub item_id: i64,
    pub style: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CiteResponseDTO {
    pub style: String,
    pub citation: String,
}

/// Saved Search DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct SavedSearchInputDTO {
    pub name: String,
    pub query: SearchQueryDTO,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SavedSearchDTO {
    pub id: i64,
    pub name: String,
    pub query: SearchQueryDTO,
    pub created_at: String,
    pub updated_at: String,
}

/// Maintenance DTOs
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct PurgeRequestDTO {
    #[serde(default)]
    pub confirm: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Default)]
pub struct BlobGcRequestDTO {
    #[serde(default)]
    pub apply: bool,
}

// Convert functions between internal domain types and DTOs
pub fn to_item_dto(item: LibraryItem) -> ItemDTO {
    ItemDTO {
        id: item.id,
        sha256: item.sha256,
        document_type: item.document_type,
        title: item.title,
        authors: item.authors,
        year: item.year.map(i64::from),
        doi: item.doi,
        isbn: item.isbn,
        arxiv_id: item.arxiv_id,
        pmid: item.pmid,
        pmcid: item.pmcid,
        abstract_text: item.abstract_text,
        journal: item.journal,
        volume: item.volume,
        issue: item.issue,
        pages: item.pages,
        publisher: item.publisher,
        url: item.url,
        starred: item.starred,
        tags: item.tags,
        version: item.version,
        created_at: item.created_at,
        updated_at: item.updated_at,
    }
}

pub fn to_attachment_dto(att: Attachment) -> AttachmentDTO {
    AttachmentDTO {
        id: att.id,
        document_id: att.document_id,
        item_id: att.item_id,
        path: att.path,
        mime_type: att.mime_type,
        size: att.size,
        sha256: att.sha256,
        blob_path: att.blob_path,
    }
}

pub fn to_collection_dto(c: Collection) -> CollectionDTO {
    CollectionDTO {
        id: c.id,
        name: c.name,
        description: c.description,
        parent_id: c.parent_id,
        created_at: c.created_at,
    }
}

pub fn to_tag_dto(t: Tag) -> TagDTO {
    TagDTO {
        id: t.id,
        name: t.name,
        created_at: t.created_at,
    }
}

pub fn to_note_dto(n: Note) -> NoteDTO {
    NoteDTO {
        id: n.id,
        item_id: n.item_id,
        content: n.content,
        created_at: n.created_at,
        updated_at: n.updated_at,
    }
}

pub fn to_annotation_dto(a: Annotation) -> AnnotationDTO {
    AnnotationDTO {
        id: a.id,
        item_id: a.item_id,
        page: a.page,
        highlight: a.highlight,
        comment: a.comment,
        bbox_json: a.bbox_json,
        created_at: a.created_at,
    }
}

pub fn to_citation_edge_dto(c: CitationEdge) -> CitationEdgeDTO {
    CitationEdgeDTO {
        id: c.id,
        citing_item_id: c.citing_item_id,
        cited_item_id: c.cited_item_id,
        created_at: c.created_at,
    }
}

pub fn to_job_dto(j: JobView) -> JobDTO {
    JobDTO {
        id: j.id,
        item_id: j.item_id,
        kind: j.kind,
        status: j.status,
        payload_json: j.payload_json,
        result_json: j.result_json,
        error: j.error,
        attempts: j.attempts,
        priority: j.priority,
        created_at: j.created_at,
        updated_at: j.updated_at,
    }
}
