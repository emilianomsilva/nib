pub mod crossref;
pub mod dblp;
pub mod dto;
pub mod google_books;
pub mod open_library;
pub mod openalex;
pub mod pubmed;
pub mod semantic_scholar;

use async_trait::async_trait;
use nib_etl::metadata::CanonicalMetadata;
use reqwest::Client;

use crate::error::EnrichError;

pub use crossref::CrossRefProvider;
pub use dblp::DblpProvider;
pub use google_books::GoogleBooksProvider;
pub use open_library::OpenLibraryProvider;
pub use openalex::OpenAlexProvider;
pub use pubmed::PubMedProvider;
pub use semantic_scholar::SemanticScholarProvider;

/// Common query parameters for looking up metadata across providers.
#[derive(Debug, Clone, Default)]
pub struct LookupQuery {
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub issn: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub arxiv_id: Option<String>,
    pub title: Option<String>,
    pub authors: Vec<String>,
}

#[allow(clippy::double_must_use)]
#[async_trait]
pub trait AcademicProvider: Send + Sync {
    /// Provider identifier (e.g. "openalex", "crossref", "pubmed", "semantic_scholar", "dblp", "google_books", "open_library").
    fn name(&self) -> &'static str;

    /// Provider precedence rank (1 = highest authority, 7 = lowest).
    fn rank(&self) -> i32;

    /// Lookup metadata given identifier or title.
    async fn lookup(
        &self,
        client: &Client,
        query: &LookupQuery,
    ) -> Result<Option<CanonicalMetadata>, EnrichError>;
}
