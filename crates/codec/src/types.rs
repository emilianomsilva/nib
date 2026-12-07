use nib_etl::metadata::CanonicalMetadata;

pub use nib_etl::metadata::METADATA_SCHEMA_VERSION;

/// Parse a string into a canonical document type key.
pub fn parse_document_type(s: &str) -> Option<&'static str> {
    match s.trim().to_lowercase().as_str() {
        "article" | "journal-article" | "journal_article" | "journalarticle" => Some("article"),
        "book" | "booksection" => Some("book"),
        "book-chapter" | "book_chapter" | "chapter" => Some("book-chapter"),
        "book-review" | "book_review" => Some("book-review"),
        "conference-abstract" | "conference_abstract" => Some("conference-abstract"),
        "conference-paper"
        | "conference_paper"
        | "proceedings-article"
        | "proceedings_article"
        | "conference"
        | "conferencepaper" => Some("conference-paper"),
        "data-paper" | "data_paper" => Some("data-paper"),
        "dataset" => Some("dataset"),
        "dissertation" | "thesis" | "phdthesis" | "mastersthesis" => Some("dissertation"),
        "editorial" => Some("editorial"),
        "erratum" => Some("erratum"),
        "letter" => Some("letter"),
        "libguides" | "libguide" | "webpage" | "web-page" | "web_page" => Some("libguides"),
        "other" | "reference" | "patent" => Some("other"),
        "paratext" => Some("paratext"),
        "peer-review" | "peer_review" => Some("peer-review"),
        "preprint" | "posted-content" => Some("preprint"),
        "reference-entry" | "reference_entry" | "entry" => Some("reference-entry"),
        "report" | "techreport" => Some("report"),
        "retraction" => Some("retraction"),
        "review" => Some("review"),
        "software" => Some("software"),
        "software-paper" | "software_paper" => Some("software-paper"),
        "standard" => Some("standard"),
        "supplementary-materials" | "supplementary_materials" | "supplement" => {
            Some("supplementary-materials")
        }
        _ => None,
    }
}

/// Classifies a document's type based on available metadata signals.
pub fn classify_document_type(meta: &CanonicalMetadata) -> &'static str {
    nib_etl::metadata::classify_document_type(meta).key()
}

/// Creates an empty CanonicalMetadata struct initialized to version 1.
pub fn empty_canonical_metadata() -> CanonicalMetadata {
    CanonicalMetadata {
        schema_version: METADATA_SCHEMA_VERSION,
        title: String::new(),
        authors: Vec::new(),
        journal: None,
        year: None,
        doi: None,
        abstract_text: None,
        topics: Vec::new(),
        oa_pdf_url: None,
        source_type: None,
        source_type_raw: None,
        is_retracted: None,
        volume: None,
        issue: None,
        pages: None,
        publisher: None,
        issn: None,
        isbn: None,
        url: None,
        editors: Vec::new(),
        cited_by_count: None,
        language: None,
        date: None,
        pmid: None,
        pmcid: None,
        arxiv_id: None,
        conference_name: None,
        series: None,
        place: None,
        journal_abbreviation: None,
        number_of_pages: None,
        short_title: None,
        rights: None,
        container_title: None,
        book_title: None,
        edition: None,
        chapter_number: None,
        institution: None,
        report_number: None,
        conference_date: None,
        site_title: None,
        access_date: None,
        creators: Vec::new(),
        identifiers: Vec::new(),
        provenance: std::collections::BTreeMap::new(),
        type_specific: std::collections::BTreeMap::new(),
    }
}
