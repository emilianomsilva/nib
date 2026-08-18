use toth_etl::metadata::{CanonicalMetadata, IdentifierKind};

pub use toth_etl::metadata::METADATA_SCHEMA_VERSION;

/// Parse a string into a canonical document type key.
pub fn parse_document_type(s: &str) -> Option<&'static str> {
    match s.trim().to_lowercase().as_str() {
        "journal-article" | "journal_article" | "article" | "journalarticle" => {
            Some("journal-article")
        }
        "book" | "booksection" => Some("book"),
        "book-chapter" | "book_chapter" => Some("book-chapter"),
        "proceedings-article"
        | "proceedings_article"
        | "conference-paper"
        | "conference_paper"
        | "conference"
        | "conferencepaper" => Some("conference-paper"),
        "thesis" | "dissertation" => Some("thesis"),
        "preprint" => Some("preprint"),
        "dataset" => Some("dataset"),
        "standard" => Some("standard"),
        "patent" => Some("patent"),
        "webpage" | "web-page" | "web_page" => Some("webpage"),
        "report" => Some("report"),
        "other" | "reference" => Some("other"),
        _ => None,
    }
}

/// Classifies a document's type based on available metadata signals.
pub fn classify_document_type(meta: &CanonicalMetadata) -> &'static str {
    // 1. If source_type is set, try parsing it
    if let Some(ref st) = meta.source_type {
        if !st.trim().is_empty() {
            if let Some(dt) = parse_document_type(st) {
                return dt;
            }
        }
    }

    // 2. ISBN identifier -> Book
    for id in &meta.identifiers {
        if id.kind == IdentifierKind::Isbn && !id.value.trim().is_empty() {
            return "book";
        }
    }

    // 3. arXiv id -> Preprint
    if let Some(ref arxiv) = meta.arxiv_id {
        if !arxiv.trim().is_empty() {
            return "preprint";
        }
    }

    // 4. DOI + journal/volume/issue -> JournalArticle
    if let Some(ref doi) = meta.doi {
        if !doi.trim().is_empty() {
            let has_journal = meta.journal.as_ref().is_some_and(|j| !j.trim().is_empty());
            let has_vol = meta.volume.as_ref().is_some_and(|v| !v.trim().is_empty());
            let has_issue = meta.issue.as_ref().is_some_and(|i| !i.trim().is_empty());
            if has_journal || has_vol || has_issue {
                return "journal-article";
            }
        }
    }

    // 5. conference_name -> ConferencePaper
    if let Some(ref conf) = meta.conference_name {
        if !conf.trim().is_empty() {
            return "conference-paper";
        }
    }

    // 6. institution -> Thesis
    if let Some(ref inst) = meta.institution {
        if !inst.trim().is_empty() {
            return "thesis";
        }
    }

    // 7. report_number -> Report
    if let Some(ref rep) = meta.report_number {
        if !rep.trim().is_empty() {
            return "report";
        }
    }

    // 8. source_type epub/pdf + isbn -> Book
    if let Some(ref st) = meta.source_type {
        let st_lower = st.to_lowercase();
        if (st_lower == "epub" || st_lower == "pdf")
            && meta.isbn.as_ref().is_some_and(|i| !i.trim().is_empty())
        {
            return "book";
        }
    }

    // 9. source_type html/webpage -> Webpage
    if let Some(ref st) = meta.source_type {
        let st_lower = st.to_lowercase();
        if st_lower == "html" || st_lower == "webpage" {
            return "webpage";
        }
    }

    // 10. Fallback
    "other"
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
