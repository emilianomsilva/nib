use utoipa::OpenApi;

use crate::dto::*;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Nib HTTP API",
        version = "1.1.0",
        description = "Headless local-first reference-management API. OpenAlex is the canonical automatic metadata provider; alternative providers are sequential fallbacks or explicit user-selected previews. Bibliographic state is authoritative while full-text search is maintained in a rebuildable derived index."
    ),
    components(schemas(
        ErrorResponse,
        FieldErrorDTO,
        HealthResponseDTO,
        DatabaseInfoDTO,
        IngestPathRequestDTO,
        IngestResponseDTO,
        IndexPathsRequestDTO,
        IndexStatsDTO,
        IndexRunDTO,
        SearchFilterDTO,
        SearchPageDTO,
        SearchQueryDTO,
        SearchHitDTO,
        SearchResultDTO,
        ItemDTO,
        ItemInputDTO,
        ItemPageDTO,
        LibraryPageDTO,
        LibraryQueryParams,
        AttachmentDTO,
        ProcessingStateDTO,
        ChunkResultDTO,
        ChunkDTO,
        ChunkPageDTO,
        CollectionDTO,
        CollectionInputDTO,
        TagDTO,
        TagInputDTO,
        NoteDTO,
        NoteInputDTO,
        NoteUpdateDTO,
        AnnotationDTO,
        AnnotationInputDTO,
        CitationEdgeDTO,
        CitationInputDTO,
        JobDTO,
        DedupCandidateDTO,
        DedupResultDTO,
        MergeRequestDTO,
        DuplicateReviewListResponseDTO,
        ImportRequestDTO,
        ImportResponseDTO,
        ExportRequestDTO,
        ExportResponseDTO,
        CiteRequestDTO,
        CiteResponseDTO,
        SavedSearchInputDTO,
        SavedSearchDTO,
        PurgeRequestDTO,
        BlobGcRequestDTO
    ))
)]
pub struct ApiDoc;
