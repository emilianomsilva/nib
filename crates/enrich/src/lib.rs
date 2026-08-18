//! Deterministic multi-provider academic metadata enrichment and merge engine for Toth.

pub mod cache;
pub mod engine;
pub mod error;
pub mod merge;
pub mod normalize;
pub mod providers;
pub mod rate_limiter;

pub use cache::{CachedResponse, DiskCache, CACHE_TTL};
pub use engine::{
    supported_providers, EnrichOutcome, EnrichmentConfig, EnrichmentEngine, ProviderTrace,
};
pub use error::EnrichError;
pub use merge::{get_provider_rank, has_higher_authority, merge_canonical_metadata};
pub use normalize::{
    clone_and_normalize, normalize_arxiv_id, normalize_doi, normalize_isbn, normalize_issn,
    normalize_language, normalize_pmcid, normalize_pmid, normalize_source_type,
    page_count_from_range, sync_identifiers,
};
pub use providers::{
    AcademicProvider, CrossRefProvider, DblpProvider, GoogleBooksProvider, LookupQuery,
    OpenAlexProvider, OpenLibraryProvider, PubMedProvider, SemanticScholarProvider,
};
pub use rate_limiter::{calculate_backoff, CircuitBreaker, TokenBucket};
