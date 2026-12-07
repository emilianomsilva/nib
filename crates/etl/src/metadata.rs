//! Internal, schema-conforming metadata adapter for the ETL boundary.
//!
//! This module owns the canonical metadata vocabulary used by `nib-etl`. It
//! deliberately does **not** depend on the root `nib-metadata` crate: the
//! ETL crate is a self-contained extraction boundary whose metadata JSON must
//! validate against `schemas/canonical-metadata-v1.schema.json` (Draft
//! 2020-12). The types below mirror that schema exactly so that serialized
//! output is a valid canonical record.

use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;

use regex::Regex;
use serde::{Deserialize, Serialize};

/// Schema version for [`CanonicalMetadata`].
pub const METADATA_SCHEMA_VERSION: u32 = 1;

/// Metadata collected from a document at the ETL boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperMeta {
    pub title: String,
    pub authors: Vec<String>,
    pub journal: Option<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub abstract_text: Option<String>,
    pub topics: Vec<String>,
    pub oa_pdf_url: Option<String>,
    pub source_type: Option<String>,
    pub source_type_raw: Option<String>,
    pub is_retracted: Option<bool>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
    pub issn: Option<String>,
    pub isbn: Option<String>,
    pub url: Option<String>,
    pub editors: Vec<String>,
    pub cited_by_count: Option<i32>,
    pub language: Option<String>,
    pub date: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub arxiv_id: Option<String>,
    pub conference_name: Option<String>,
    pub series: Option<String>,
    pub place: Option<String>,
    pub journal_abbreviation: Option<String>,
    pub number_of_pages: Option<i32>,
    pub short_title: Option<String>,
    pub rights: Option<String>,
}

impl PaperMeta {
    /// Create an empty metadata record with a known title.
    pub fn empty_with_title(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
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
        }
    }
}

/// A creator with an explicit role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creator {
    pub name: String,
    pub role: CreatorRole,
}

/// Supported creator roles (kebab-case in serialized form).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CreatorRole {
    Author,
    Editor,
    Translator,
    Compiler,
    Corporate,
}

/// A normalized identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identifier {
    pub kind: IdentifierKind,
    pub value: String,
}

/// Identifier kinds supported by the metadata contract (kebab-case).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IdentifierKind {
    Doi,
    Isbn,
    Issn,
    Pmid,
    Pmcid,
    Arxiv,
}

/// Source information for a canonical field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldProvenance {
    pub source: String,
    pub field: String,
}

/// Canonical metadata exchanged across the ETL boundary.
///
/// Every field in the v1 schema is present so that serialized output is a
/// complete, schema-valid canonical record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalMetadata {
    pub schema_version: u32,
    pub title: String,
    pub authors: Vec<String>,
    pub journal: Option<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub abstract_text: Option<String>,
    pub topics: Vec<String>,
    pub oa_pdf_url: Option<String>,
    pub source_type: Option<String>,
    pub source_type_raw: Option<String>,
    pub is_retracted: Option<bool>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
    pub issn: Option<String>,
    pub isbn: Option<String>,
    pub url: Option<String>,
    pub editors: Vec<String>,
    pub cited_by_count: Option<i32>,
    pub language: Option<String>,
    pub date: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub arxiv_id: Option<String>,
    pub conference_name: Option<String>,
    pub series: Option<String>,
    pub place: Option<String>,
    pub journal_abbreviation: Option<String>,
    pub number_of_pages: Option<i32>,
    pub short_title: Option<String>,
    pub rights: Option<String>,
    pub container_title: Option<String>,
    pub book_title: Option<String>,
    pub edition: Option<String>,
    pub chapter_number: Option<String>,
    pub institution: Option<String>,
    pub report_number: Option<String>,
    pub conference_date: Option<String>,
    pub site_title: Option<String>,
    pub access_date: Option<String>,
    pub creators: Vec<Creator>,
    pub identifiers: Vec<Identifier>,
    pub provenance: BTreeMap<String, FieldProvenance>,
    pub type_specific: BTreeMap<String, serde_json::Value>,
}

impl From<PaperMeta> for CanonicalMetadata {
    fn from(meta: PaperMeta) -> Self {
        let is_book_chapter = matches!(meta.source_type.as_deref(), Some("book-chapter"));
        let mut creators = meta
            .authors
            .iter()
            .cloned()
            .map(|name| Creator {
                name,
                role: CreatorRole::Author,
            })
            .collect::<Vec<_>>();
        creators.extend(meta.editors.iter().cloned().map(|name| Creator {
            name,
            role: CreatorRole::Editor,
        }));
        let identifiers = [
            (IdentifierKind::Doi, meta.doi.clone()),
            (IdentifierKind::Isbn, meta.isbn.clone()),
            (IdentifierKind::Issn, meta.issn.clone()),
            (IdentifierKind::Pmid, meta.pmid.clone()),
            (IdentifierKind::Pmcid, meta.pmcid.clone()),
            (IdentifierKind::Arxiv, meta.arxiv_id.clone()),
        ]
        .into_iter()
        .filter_map(|(kind, value)| value.map(|value| Identifier { kind, value }))
        .collect();
        Self {
            schema_version: METADATA_SCHEMA_VERSION,
            title: meta.title,
            authors: meta.authors,
            journal: meta.journal.clone(),
            year: meta.year,
            doi: meta.doi,
            abstract_text: meta.abstract_text,
            topics: meta.topics,
            oa_pdf_url: meta.oa_pdf_url,
            source_type: meta.source_type,
            source_type_raw: meta.source_type_raw,
            is_retracted: meta.is_retracted,
            volume: meta.volume,
            issue: meta.issue,
            pages: meta.pages,
            publisher: meta.publisher,
            issn: meta.issn,
            isbn: meta.isbn,
            url: meta.url,
            editors: meta.editors,
            cited_by_count: meta.cited_by_count,
            language: meta.language,
            date: meta.date,
            pmid: meta.pmid,
            pmcid: meta.pmcid,
            arxiv_id: meta.arxiv_id,
            conference_name: meta.conference_name,
            series: meta.series,
            place: meta.place,
            journal_abbreviation: meta.journal_abbreviation,
            number_of_pages: meta.number_of_pages,
            short_title: meta.short_title,
            rights: meta.rights,
            container_title: (!is_book_chapter).then(|| meta.journal.clone()).flatten(),
            book_title: is_book_chapter.then_some(meta.journal).flatten(),
            edition: None,
            chapter_number: None,
            institution: None,
            report_number: None,
            conference_date: None,
            site_title: None,
            access_date: None,
            creators,
            identifiers,
            provenance: BTreeMap::new(),
            type_specific: BTreeMap::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// DocumentType
// ---------------------------------------------------------------------------

/// The type of a scholarly document (kebab-case in serialized form).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DocumentType {
    Article,
    Book,
    BookChapter,
    BookReview,
    ConferenceAbstract,
    ConferencePaper,
    DataPaper,
    Dataset,
    Dissertation,
    Editorial,
    Erratum,
    Letter,
    Libguides,
    Other,
    Paratext,
    PeerReview,
    Preprint,
    ReferenceEntry,
    Report,
    Retraction,
    Review,
    Software,
    SoftwarePaper,
    Standard,
    SupplementaryMaterials,
}

impl DocumentType {
    /// Canonical kebab-case key used in serialised metadata.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Book => "book",
            Self::BookChapter => "book-chapter",
            Self::BookReview => "book-review",
            Self::ConferenceAbstract => "conference-abstract",
            Self::ConferencePaper => "conference-paper",
            Self::DataPaper => "data-paper",
            Self::Dataset => "dataset",
            Self::Dissertation => "dissertation",
            Self::Editorial => "editorial",
            Self::Erratum => "erratum",
            Self::Letter => "letter",
            Self::Libguides => "libguides",
            Self::Other => "other",
            Self::Paratext => "paratext",
            Self::PeerReview => "peer-review",
            Self::Preprint => "preprint",
            Self::ReferenceEntry => "reference-entry",
            Self::Report => "report",
            Self::Retraction => "retraction",
            Self::Review => "review",
            Self::Software => "software",
            Self::SoftwarePaper => "software-paper",
            Self::Standard => "standard",
            Self::SupplementaryMaterials => "supplementary-materials",
        }
    }

    /// All 25 supported document types.
    pub const ALL: &'static [DocumentType] = &[
        Self::Article,
        Self::Book,
        Self::BookChapter,
        Self::BookReview,
        Self::ConferenceAbstract,
        Self::ConferencePaper,
        Self::DataPaper,
        Self::Dataset,
        Self::Dissertation,
        Self::Editorial,
        Self::Erratum,
        Self::Letter,
        Self::Libguides,
        Self::Other,
        Self::Paratext,
        Self::PeerReview,
        Self::Preprint,
        Self::ReferenceEntry,
        Self::Report,
        Self::Retraction,
        Self::Review,
        Self::Software,
        Self::SoftwarePaper,
        Self::Standard,
        Self::SupplementaryMaterials,
    ];

    /// Return the list of canonical fields relevant for this document type stencil.
    #[must_use]
    pub const fn recipe_fields(self) -> &'static [&'static str] {
        match self {
            Self::Article => &["journal", "volume", "issue", "pages", "issn", "doi"],
            Self::Book => &[
                "publisher",
                "isbn",
                "place",
                "number_of_pages",
                "edition",
                "series",
            ],
            Self::BookChapter => &[
                "book_title",
                "chapter_number",
                "publisher",
                "isbn",
                "pages",
                "place",
                "series",
                "edition",
                "doi",
            ],
            Self::BookReview => &["journal", "volume", "issue", "pages", "issn", "doi"],
            Self::ConferenceAbstract => &["conference_name", "conference_date", "place", "doi"],
            Self::ConferencePaper => &[
                "conference_name",
                "conference_date",
                "place",
                "series",
                "publisher",
                "pages",
                "doi",
            ],
            Self::DataPaper => &["journal", "volume", "issue", "pages", "issn", "doi"],
            Self::Dataset => &["publisher", "doi", "url", "rights", "date"],
            Self::Dissertation => &[
                "institution",
                "publisher",
                "place",
                "number_of_pages",
                "doi",
                "url",
            ],
            Self::Editorial => &["journal", "volume", "issue", "pages", "issn", "doi"],
            Self::Erratum => &["journal", "volume", "issue", "pages", "issn", "doi"],
            Self::Letter => &["journal", "volume", "issue", "pages", "issn", "doi", "date"],
            Self::Libguides => &[
                "site_title",
                "institution",
                "publisher",
                "url",
                "access_date",
                "date",
            ],
            Self::Other => &["publisher", "url", "doi", "date"],
            Self::Paratext => &["journal", "volume", "issue", "pages", "publisher", "doi"],
            Self::PeerReview => &["journal", "volume", "issue", "pages", "doi", "date"],
            Self::Preprint => &["doi", "arxiv_id", "institution", "publisher", "url"],
            Self::ReferenceEntry => &[
                "book_title",
                "publisher",
                "isbn",
                "pages",
                "place",
                "series",
                "edition",
                "doi",
                "url",
            ],
            Self::Report => &[
                "report_number",
                "institution",
                "publisher",
                "place",
                "number_of_pages",
                "doi",
                "url",
            ],
            Self::Retraction => &["journal", "volume", "issue", "pages", "doi", "issn"],
            Self::Review => &["journal", "volume", "issue", "pages", "issn", "doi"],
            Self::Software => &[
                "publisher",
                "url",
                "doi",
                "rights",
                "institution",
                "edition",
            ],
            Self::SoftwarePaper => &["journal", "volume", "issue", "pages", "issn", "doi", "url"],
            Self::Standard => &[
                "publisher",
                "report_number",
                "institution",
                "place",
                "number_of_pages",
                "doi",
                "url",
            ],
            Self::SupplementaryMaterials => &["container_title", "doi", "url", "date"],
        }
    }
}

impl std::str::FromStr for DocumentType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "article" | "journal-article" | "journal_article" | "journalArticle" => {
                Ok(Self::Article)
            }
            "book" | "bookSection" => Ok(Self::Book),
            "book-chapter" | "book_chapter" | "BookSection" | "chapter" => Ok(Self::BookChapter),
            "book-review" | "book_review" => Ok(Self::BookReview),
            "conference-abstract" | "conference_abstract" => Ok(Self::ConferenceAbstract),
            "conference-paper"
            | "conference_paper"
            | "proceedings-article"
            | "proceedings_article"
            | "conference"
            | "ConferencePaper" => Ok(Self::ConferencePaper),
            "data-paper" | "data_paper" => Ok(Self::DataPaper),
            "dataset" | "Dataset" => Ok(Self::Dataset),
            "dissertation" | "thesis" | "Thesis" | "phdthesis" | "mastersthesis" => {
                Ok(Self::Dissertation)
            }
            "editorial" | "Editorial" => Ok(Self::Editorial),
            "erratum" | "Erratum" => Ok(Self::Erratum),
            "letter" | "Letter" => Ok(Self::Letter),
            "libguides" | "libguide" | "webpage" | "web-page" | "web_page" => Ok(Self::Libguides),
            "other" | "reference" | "patent" => Ok(Self::Other),
            "paratext" | "Paratext" => Ok(Self::Paratext),
            "peer-review" | "peer_review" => Ok(Self::PeerReview),
            "preprint" | "Preprint" | "posted-content" => Ok(Self::Preprint),
            "reference-entry" | "reference_entry" | "entry" => Ok(Self::ReferenceEntry),
            "report" | "Report" | "techreport" => Ok(Self::Report),
            "retraction" | "Retraction" => Ok(Self::Retraction),
            "review" | "Review" => Ok(Self::Review),
            "software" | "Software" => Ok(Self::Software),
            "software-paper" | "software_paper" => Ok(Self::SoftwarePaper),
            "standard" | "Standard" => Ok(Self::Standard),
            "supplementary-materials" | "supplementary_materials" | "supplement" => {
                Ok(Self::SupplementaryMaterials)
            }
            _ => Err(format!("unknown document type: {s}")),
        }
    }
}

/// Heuristically classify a document's type based on available metadata signals.
#[must_use]
pub fn classify_document_type(meta: &CanonicalMetadata) -> DocumentType {
    if let Some(ref st) = meta.source_type {
        if let Ok(dt) = DocumentType::from_str(st) {
            return dt;
        }
    }
    if meta
        .identifiers
        .iter()
        .any(|id| id.kind == IdentifierKind::Isbn)
    {
        return DocumentType::Book;
    }
    if meta.arxiv_id.is_some() {
        return DocumentType::Preprint;
    }
    if meta.doi.is_some()
        && (meta.journal.is_some() || meta.volume.is_some() || meta.issue.is_some())
    {
        return DocumentType::Article;
    }
    if meta.conference_name.is_some() {
        return DocumentType::ConferencePaper;
    }
    if meta.institution.is_some() {
        return DocumentType::Dissertation;
    }
    if meta.report_number.is_some() {
        return DocumentType::Report;
    }
    if let Some(ref st) = meta.source_type {
        if (st == "epub" || st == "pdf") && meta.isbn.is_some() {
            return DocumentType::Book;
        }
    }
    if let Some(ref st) = meta.source_type {
        if st == "html" || st == "webpage" || st == "libguides" {
            return DocumentType::Libguides;
        }
    }
    DocumentType::Other
}

/// Populate `type_specific` from the canonical fields that match the document
/// type's stencil.
pub fn populate_type_specific(meta: &mut CanonicalMetadata) {
    let dt = classify_document_type(meta);
    let mut map = BTreeMap::new();

    for field in dt.recipe_fields() {
        let val: Option<String> = match *field {
            "journal" => meta.journal.clone(),
            "volume" => meta.volume.clone(),
            "issue" => meta.issue.clone(),
            "pages" => meta.pages.clone(),
            "issn" => meta.issn.clone(),
            "isbn" => meta.isbn.clone(),
            "doi" => meta.doi.clone(),
            "publisher" => meta.publisher.clone(),
            "place" => meta.place.clone(),
            "edition" => meta.edition.clone(),
            "series" => meta.series.clone(),
            "number_of_pages" => meta.number_of_pages.map(|n| n.to_string()),
            "book_title" => meta.book_title.clone(),
            "chapter_number" => meta.chapter_number.clone(),
            "conference_name" => meta.conference_name.clone(),
            "conference_date" => meta.conference_date.clone(),
            "institution" => meta.institution.clone(),
            "report_number" => meta.report_number.clone(),
            "url" => meta.url.clone(),
            "arxiv_id" => meta.arxiv_id.clone(),
            "site_title" => meta.site_title.clone(),
            "access_date" => meta.access_date.clone(),
            "rights" => meta.rights.clone(),
            "date" => meta.date.clone(),
            "container_title" => meta.container_title.clone(),
            _ => None,
        };
        if let Some(v) = val {
            if !v.is_empty() {
                map.insert((*field).to_string(), serde_json::Value::String(v));
            }
        }
    }

    meta.type_specific = map;
}

// ---------------------------------------------------------------------------
// Deterministic schema validation
// ---------------------------------------------------------------------------

/// The set of top-level fields required by the v1 schema, in schema order.
const V1_REQUIRED_FIELDS: &[&str] = &[
    "schema_version",
    "title",
    "authors",
    "journal",
    "year",
    "doi",
    "abstract_text",
    "topics",
    "oa_pdf_url",
    "source_type",
    "source_type_raw",
    "is_retracted",
    "volume",
    "issue",
    "pages",
    "publisher",
    "issn",
    "isbn",
    "url",
    "editors",
    "cited_by_count",
    "language",
    "date",
    "pmid",
    "pmcid",
    "arxiv_id",
    "conference_name",
    "series",
    "place",
    "journal_abbreviation",
    "number_of_pages",
    "short_title",
    "rights",
    "container_title",
    "book_title",
    "edition",
    "chapter_number",
    "institution",
    "report_number",
    "conference_date",
    "site_title",
    "access_date",
    "creators",
    "identifiers",
    "provenance",
    "type_specific",
];

/// Scalar fields that must be `["string", "null"]` in the v1 schema.
const V1_NULLABLE_STRING_FIELDS: &[&str] = &[
    "journal",
    "doi",
    "abstract_text",
    "oa_pdf_url",
    "source_type_raw",
    "volume",
    "issue",
    "pages",
    "publisher",
    "issn",
    "isbn",
    "url",
    "language",
    "date",
    "pmid",
    "pmcid",
    "arxiv_id",
    "conference_name",
    "series",
    "place",
    "journal_abbreviation",
    "short_title",
    "rights",
    "container_title",
    "book_title",
    "edition",
    "chapter_number",
    "institution",
    "report_number",
    "conference_date",
    "site_title",
    "access_date",
];

/// Scalar fields that must be `["integer", "null"]` in the v1 schema.
const V1_NULLABLE_INTEGER_FIELDS: &[&str] = &["year", "cited_by_count", "number_of_pages"];

/// Array-of-string fields in the v1 schema.
const V1_STRING_ARRAY_FIELDS: &[&str] = &["authors", "editors", "topics"];

/// Canonical `source_type` enum values.
const V1_SOURCE_TYPES: &[&str] = &[
    "article",
    "book",
    "book-chapter",
    "book-review",
    "conference-abstract",
    "conference-paper",
    "data-paper",
    "dataset",
    "dissertation",
    "editorial",
    "erratum",
    "letter",
    "libguides",
    "other",
    "paratext",
    "peer-review",
    "preprint",
    "reference-entry",
    "report",
    "retraction",
    "review",
    "software",
    "software-paper",
    "standard",
    "supplementary-materials",
];

/// Canonical creator role enum values.
const V1_CREATOR_ROLES: &[&str] = &["author", "editor", "translator", "compiler", "corporate"];

/// Canonical identifier kind enum values.
const V1_IDENTIFIER_KINDS: &[&str] = &["doi", "isbn", "issn", "pmid", "pmcid", "arxiv"];

/// Deterministically validate a serialized metadata value against the v1
/// canonical schema (Draft 2020-12). This is a self-contained, dependency-free
/// check that mirrors the schema's structural constraints so the ETL boundary
/// never emits a non-conforming record.
pub fn validate_against_v1_schema(value: &serde_json::Value) -> Result<(), String> {
    let obj = value
        .as_object()
        .ok_or_else(|| "metadata must be a JSON object".to_string())?;

    for field in V1_REQUIRED_FIELDS {
        if !obj.contains_key(*field) {
            return Err(format!("missing required field: {field}"));
        }
    }
    for key in obj.keys() {
        if !V1_REQUIRED_FIELDS.contains(&key.as_str()) {
            return Err(format!("unexpected additional property: {key}"));
        }
    }

    if obj["schema_version"].as_u64() != Some(1) {
        return Err("schema_version must be exactly 1".to_string());
    }
    if !obj["title"].is_string() {
        return Err("title must be a string".to_string());
    }
    if !obj["is_retracted"].is_null() && !obj["is_retracted"].is_boolean() {
        return Err("is_retracted must be a boolean or null".to_string());
    }

    for field in V1_STRING_ARRAY_FIELDS {
        let arr = obj[*field]
            .as_array()
            .ok_or_else(|| format!("{field} must be an array"))?;
        if arr.iter().any(|v| !v.is_string()) {
            return Err(format!("{field} must contain only strings"));
        }
    }

    for field in V1_NULLABLE_STRING_FIELDS {
        let v = &obj[*field];
        if !v.is_null() && !v.is_string() {
            return Err(format!("{field} must be a string or null"));
        }
    }
    for field in V1_NULLABLE_INTEGER_FIELDS {
        let v = &obj[*field];
        if !v.is_null() && !v.is_i64() {
            return Err(format!("{field} must be an integer or null"));
        }
    }

    if let Some(st) = obj["source_type"].as_str() {
        if !V1_SOURCE_TYPES.contains(&st) {
            return Err(format!("invalid source_type: {st}"));
        }
    } else if !obj["source_type"].is_null() {
        return Err("source_type must be a string or null".to_string());
    }

    let creators = obj["creators"]
        .as_array()
        .ok_or_else(|| "creators must be an array".to_string())?;
    for (i, creator) in creators.iter().enumerate() {
        let c = creator
            .as_object()
            .ok_or_else(|| format!("creators[{i}] must be an object"))?;
        if c.len() != 2 || !c.contains_key("name") || !c.contains_key("role") {
            return Err(format!("creators[{i}] must have exactly name and role"));
        }
        if !c["name"].is_string() {
            return Err(format!("creators[{i}].name must be a string"));
        }
        let role = c["role"]
            .as_str()
            .ok_or_else(|| format!("creators[{i}].role must be a string"))?;
        if !V1_CREATOR_ROLES.contains(&role) {
            return Err(format!("creators[{i}].role invalid: {role}"));
        }
    }

    let identifiers = obj["identifiers"]
        .as_array()
        .ok_or_else(|| "identifiers must be an array".to_string())?;
    for (i, identifier) in identifiers.iter().enumerate() {
        let id = identifier
            .as_object()
            .ok_or_else(|| format!("identifiers[{i}] must be an object"))?;
        if id.len() != 2 || !id.contains_key("kind") || !id.contains_key("value") {
            return Err(format!("identifiers[{i}] must have exactly kind and value"));
        }
        let kind = id["kind"]
            .as_str()
            .ok_or_else(|| format!("identifiers[{i}].kind must be a string"))?;
        if !V1_IDENTIFIER_KINDS.contains(&kind) {
            return Err(format!("identifiers[{i}].kind invalid: {kind}"));
        }
        if !id["value"].is_string() {
            return Err(format!("identifiers[{i}].value must be a string"));
        }
    }

    let provenance = obj["provenance"]
        .as_object()
        .ok_or_else(|| "provenance must be an object".to_string())?;
    for (key, entry) in provenance {
        let e = entry
            .as_object()
            .ok_or_else(|| format!("provenance[{key}] must be an object"))?;
        if e.len() != 2 || !e.contains_key("source") || !e.contains_key("field") {
            return Err(format!(
                "provenance[{key}] must have exactly source and field"
            ));
        }
        if !e["source"].is_string() || !e["field"].is_string() {
            return Err(format!(
                "provenance[{key}] source and field must be strings"
            ));
        }
    }

    if !obj["type_specific"].is_object() {
        return Err("type_specific must be an object".to_string());
    }

    Ok(())
}

/// Serialize this metadata to a canonical JSON string, validating it against
/// the v1 schema first. Returns the JSON string on success.
pub fn to_validated_json(meta: &CanonicalMetadata) -> Result<String, String> {
    let value = serde_json::to_value(meta).map_err(|e| e.to_string())?;
    validate_against_v1_schema(&value)?;
    serde_json::to_string(&value).map_err(|e| e.to_string())
}

/// Load a PDF document from memory when bytes are available, falling back
/// to the filesystem path. Bytes-mode ingestion (multipart uploads) never
/// has a real file on disk, so loading from memory is required to read the
/// Info dict, XMP metadata, and link annotations.
fn load_pdf_document(path: &Path, bytes: &[u8]) -> Option<lopdf::Document> {
    if !bytes.is_empty() {
        if let Ok(doc) = lopdf::Document::load_mem(bytes) {
            return Some(doc);
        }
    }
    lopdf::Document::load(path).ok()
}

/// Extract all offline-available metadata from a PDF.
/// Uses lopdf for structural fields (Info dict, XMP, link annotations)
/// and the already-extracted full_text for text-based identifier regex.
/// The document is loaded from memory when bytes are provided (the
/// multipart/bytes ingestion path), falling back to the filesystem path.
pub fn extract_pdf_metadata(
    path: &Path,
    bytes: &[u8],
    full_text: &str,
    total_pages: usize,
) -> CanonicalMetadata {
    let doc = load_pdf_document(path, bytes);
    let doc = match doc {
        Some(d) => d,
        None => {
            let mut p = PaperMeta::empty_with_title(title_from_text(full_text));
            p.number_of_pages = Some(total_pages as i32);
            let mut meta: CanonicalMetadata = p.into();
            apply_text_regex(&mut meta, full_text);
            return meta;
        }
    };

    let mut meta = extract_info_dict(&doc);
    if !is_usable_title(&meta.title) {
        meta.title = String::new();
        meta.provenance.remove("title");
    }
    extract_xmp(&doc, &mut meta);

    if meta.doi.is_none() {
        meta.doi = find_doi(full_text);
    }
    if meta.arxiv_id.is_none() {
        meta.arxiv_id = find_arxiv_id(full_text);
    }
    if meta.isbn.is_none() {
        meta.isbn = find_isbn(full_text);
    }
    if meta.issn.is_none() {
        if let Some(found) = find_issn(full_text) {
            meta.issn = Some(found);
        }
    }
    if meta.pmid.is_none() {
        meta.pmid = find_pmid(full_text);
    }

    if meta.doi.is_none() {
        meta.doi = extract_doi_from_links(&doc);
    }

    if meta.authors.is_empty() {
        if let Some(author) = extract_author_from_filename(path) {
            meta.authors = vec![author];
        }
    }

    if meta.title.is_empty() {
        meta.title = title_from_text(full_text);
    }

    meta.number_of_pages = Some(total_pages as i32);
    meta
}

/// Extract a usable title from extracted text: first the line-heuristic,
/// then the first non-empty line. Results that fail the usability check
/// are skipped so corruption never wins over the fallback.
fn title_from_text(full_text: &str) -> String {
    extract_title(full_text)
        .filter(|t| is_usable_title(t))
        .or_else(|| {
            full_text
                .lines()
                .map(str::trim)
                .map(|l| l.trim_start_matches('#').trim())
                .filter(|l| !l.is_empty())
                .find(|l| is_usable_title(l))
                .map(|l| l.to_owned())
        })
        .unwrap_or_default()
}

fn apply_text_regex(meta: &mut CanonicalMetadata, full_text: &str) {
    if meta.doi.is_none() {
        meta.doi = find_doi(full_text);
    }
    if meta.arxiv_id.is_none() {
        meta.arxiv_id = find_arxiv_id(full_text);
    }
    if meta.isbn.is_none() {
        meta.isbn = find_isbn(full_text);
    }
    if meta.issn.is_none() {
        if let Some(found) = find_issn(full_text) {
            meta.issn = Some(found);
        }
    }
    if meta.pmid.is_none() {
        meta.pmid = find_pmid(full_text);
    }
}

fn extract_info_dict(doc: &lopdf::Document) -> CanonicalMetadata {
    let mut p = PaperMeta::empty_with_title(String::new());

    let info_ref = match doc.trailer.get(b"Info") {
        Ok(r) => r,
        Err(_) => return p.into(),
    };
    let resolved = doc
        .dereference(info_ref)
        .map(|(_, o)| o)
        .unwrap_or(info_ref);
    let dict = match resolved.as_dict() {
        Ok(d) => d,
        Err(_) => return p.into(),
    };

    let get_text = |key: &[u8]| -> Option<String> {
        let obj = dict.get(key).ok()?;
        let bytes = obj.as_str().ok()?;
        let s = decode_pdf_string(bytes);
        let s = s.trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    };

    p.title = get_text(b"Title").unwrap_or_default();
    if let Some(author) = get_text(b"Author") {
        p.authors = vec![author];
    }
    let subject = get_text(b"Subject");
    if let Some(s) = subject.as_deref().filter(|s| is_plausible_journal(s)) {
        p.journal = Some(s.to_string());
    }
    if let Some(kw) = get_text(b"Keywords") {
        p.topics = kw
            .split([',', ';'])
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .collect();
    }
    if let Some(raw) = get_text(b"CreationDate") {
        p.date = parse_pdf_date(&raw);
    }
    p.doi = get_text(b"doi")
        .or_else(|| get_text(b"DOI"))
        .and_then(|d| find_doi(&d).or(Some(d.trim().to_string())));

    let mut meta: CanonicalMetadata = p.into();
    meta.provenance.insert(
        "title".into(),
        FieldProvenance {
            source: "etl".into(),
            field: "pdf_info_dict".into(),
        },
    );
    if !meta.authors.is_empty() {
        meta.provenance.insert(
            "authors".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "pdf_info_dict".into(),
            },
        );
    }
    if meta.journal.is_some() {
        meta.provenance.insert(
            "journal".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "pdf_info_dict".into(),
            },
        );
    }
    if meta.doi.is_some() {
        meta.provenance.insert(
            "doi".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "pdf_info_dict".into(),
            },
        );
    }
    if meta.date.is_some() {
        meta.provenance.insert(
            "date".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "pdf_info_dict".into(),
            },
        );
    }
    meta
}

fn extract_xmp(doc: &lopdf::Document, meta: &mut CanonicalMetadata) {
    let xmp = match extract_xmp_packet(doc) {
        Some(x) => x,
        None => return,
    };

    if meta.doi.is_none() {
        meta.doi = xmp_tag(&xmp, "prism:doi");
        if meta.doi.is_some() {
            meta.provenance.insert(
                "doi".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.issn.is_none() {
        meta.issn = xmp_tag(&xmp, "prism:issn");
        if meta.issn.is_some() {
            meta.provenance.insert(
                "issn".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.language.is_none() {
        meta.language = xmp_tag(&xmp, "dc:language").and_then(|l| normalize_language(&l));
        if meta.language.is_some() {
            meta.provenance.insert(
                "language".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.title.is_empty() {
        if let Some(t) = xmp_rdf_li(&xmp, "dc:title") {
            meta.title = t;
            meta.provenance.insert(
                "title".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.authors.is_empty() {
        if let Some(a) = xmp_rdf_li(&xmp, "dc:creator") {
            meta.authors = vec![a];
            meta.provenance.insert(
                "authors".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.date.is_none() {
        meta.date = xmp_tag(&xmp, "xmp:CreateDate")
            .and_then(|d| split_iso_date(&d).0.map(|_| d))
            .map(|d| {
                let (y, m, dd) = split_iso_date(&d);
                make_iso_date(y, m, dd)
            });
        if meta.date.is_some() {
            meta.provenance.insert(
                "date".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.journal.is_none() {
        let j = xmp_tag(&xmp, "prism:publicationName");
        if let Some(j) = j.filter(|j| is_plausible_journal(j)) {
            meta.journal = Some(j);
            meta.provenance.insert(
                "journal".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.volume.is_none() {
        meta.volume = xmp_tag(&xmp, "prism:volume");
        if meta.volume.is_some() {
            meta.provenance.insert(
                "volume".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.issue.is_none() {
        meta.issue = xmp_tag(&xmp, "prism:number");
        if meta.issue.is_some() {
            meta.provenance.insert(
                "issue".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.pages.is_none() {
        let start = xmp_tag(&xmp, "prism:startingPage");
        let end = xmp_tag(&xmp, "prism:endingPage");
        meta.pages = match (start, end) {
            (Some(s), Some(e)) if s != e => Some(format!("{}-{}", s, e)),
            (Some(s), _) => Some(s),
            (_, Some(e)) => Some(e),
            _ => None,
        };
        if meta.pages.is_some() {
            meta.provenance.insert(
                "pages".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.publisher.is_none() {
        meta.publisher = xmp_tag(&xmp, "dc:publisher").or_else(|| xmp_tag(&xmp, "prism:publisher"));
        if meta.publisher.is_some() {
            meta.provenance.insert(
                "publisher".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.abstract_text.is_none() {
        meta.abstract_text = xmp_rdf_li(&xmp, "dc:description");
        if meta.abstract_text.is_some() {
            meta.provenance.insert(
                "abstract_text".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.rights.is_none() {
        meta.rights = xmp_tag(&xmp, "dc:rights");
        if meta.rights.is_some() {
            meta.provenance.insert(
                "rights".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "pdf_xmp".into(),
                },
            );
        }
    }
    if meta.topics.is_empty() {
        if let Some(kw) = xmp_tag(&xmp, "dc:subject") {
            meta.topics = kw
                .split([',', ';'])
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect();
            if !meta.topics.is_empty() {
                meta.provenance.insert(
                    "topics".into(),
                    FieldProvenance {
                        source: "etl".into(),
                        field: "pdf_xmp".into(),
                    },
                );
            }
        }
    }
}

fn extract_xmp_packet(doc: &lopdf::Document) -> Option<String> {
    let root_ref = doc.trailer.get(b"Root").ok()?;
    let root = doc
        .dereference(root_ref)
        .map(|(_, o)| o)
        .unwrap_or(root_ref);
    let catalog = root.as_dict().ok()?;
    let meta_ref = catalog.get(b"Metadata").ok()?;
    let meta_obj = doc
        .dereference(meta_ref)
        .map(|(_, o)| o)
        .unwrap_or(meta_ref);
    let stream = meta_obj.as_stream().ok()?;
    let bytes = stream.decompressed_content().ok()?;
    Some(decode_pdf_string(&bytes))
}

fn xmp_tag(xmp: &str, tag: &str) -> Option<String> {
    let pattern = format!(r"(?s)<{0}[^>]*>([^<]+)</{0}>", regex::escape(tag));
    Regex::new(&pattern)
        .ok()?
        .captures(xmp)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .filter(|s| !s.is_empty())
}

fn xmp_rdf_li(xmp: &str, tag: &str) -> Option<String> {
    let pattern = format!(
        r"(?s)<{0}[^>]*>.*?<rdf:li[^>]*>([^<]+)</rdf:li>",
        regex::escape(tag)
    );
    Regex::new(&pattern)
        .ok()?
        .captures(xmp)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_pdf_date(raw: &str) -> Option<String> {
    let re = Regex::new(r"D:(\d{4})(\d{2})(\d{2})").ok()?;
    let cap = re.captures(raw)?;
    Some(format!(
        "{}-{}-{}",
        cap.get(1)?.as_str(),
        cap.get(2)?.as_str(),
        cap.get(3)?.as_str()
    ))
}

fn split_iso_date(date: &str) -> (Option<i32>, Option<u32>, Option<u32>) {
    let trimmed = date.trim();
    if trimmed.is_empty() {
        return (None, None, None);
    }
    let parts: Vec<&str> = trimmed.split(['-', '/']).collect();
    let year = parts
        .first()
        .and_then(|y| y.chars().take(4).collect::<String>().parse::<i32>().ok());
    let month = parts.get(1).and_then(|m| month_from_name(m));
    let day = parts
        .get(2)
        .and_then(|d| d.trim().parse::<u32>().ok())
        .filter(|d| (1..=31).contains(d));
    (year, month, day)
}

fn make_iso_date(year: Option<i32>, month: Option<u32>, day: Option<u32>) -> String {
    match year {
        Some(y) => match (month, day) {
            (Some(m), Some(d)) => format!("{:04}-{:02}-{:02}", y, m, d),
            (Some(m), None) => format!("{:04}-{:02}", y, m),
            _ => format!("{:04}", y),
        },
        None => String::new(),
    }
}

fn month_from_name(s: &str) -> Option<u32> {
    let t = s.trim().to_lowercase();
    if let Ok(n) = t.parse::<u32>() {
        return if (1..=12).contains(&n) { Some(n) } else { None };
    }
    const NAMES: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    for (i, name) in NAMES.iter().enumerate() {
        if t.as_str() == *name || t == name[..3] {
            return Some(i as u32 + 1);
        }
    }
    None
}

fn normalize_language(code: &str) -> Option<String> {
    let t = code.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    if t.len() == 2 && t.chars().all(|c| c.is_ascii_alphabetic()) {
        return Some(t);
    }
    let mapped = match t.as_str() {
        "eng" => "en",
        "fre" | "fra" => "fr",
        "ger" | "deu" => "de",
        "spa" => "es",
        "ita" => "it",
        "por" => "pt",
        "rus" => "ru",
        "jpn" => "ja",
        "chi" | "zho" => "zh",
        "dut" | "nld" => "nl",
        "swe" => "sv",
        "pol" => "pl",
        "kor" => "ko",
        "ara" => "ar",
        "hin" => "hi",
        "tur" => "tr",
        "dan" => "da",
        "nor" => "no",
        "fin" => "fi",
        "gre" | "ell" => "el",
        "heb" => "he",
        "cze" | "ces" => "cs",
        "hun" => "hu",
        "ukr" => "uk",
        other => other,
    };
    Some(mapped.to_string())
}

fn find_doi(text: &str) -> Option<String> {
    let re = Regex::new(r"(?i)\b10\.\d{4,9}/[-._;()/:A-Z0-9]+").ok()?;
    let mat = re.find(text)?;
    let cleaned = sanitize_doi(mat.as_str());
    if cleaned.len() > 7 {
        Some(cleaned)
    } else {
        None
    }
}

fn sanitize_doi(doi: &str) -> String {
    let mut s = doi.to_string();
    while s.ends_with('.')
        || s.ends_with(',')
        || s.ends_with(';')
        || s.ends_with('/')
        || s.ends_with(')')
    {
        s.pop();
    }
    let lower = s.to_lowercase();
    if let Some(pos) = lower.find("www.") {
        s.truncate(pos);
    } else if let Some(pos) = lower.find("http") {
        s.truncate(pos);
    }
    while s.ends_with('.') || s.ends_with('/') || s.ends_with(',') || s.ends_with(';') {
        s.pop();
    }
    s
}

fn extract_doi_from_links(doc: &lopdf::Document) -> Option<String> {
    for (_num, page_id) in doc.get_pages() {
        let page_obj = doc.get_object(page_id).ok()?;
        let page_dict = page_obj.as_dict().ok()?;
        let annots_ref = match page_dict.get(b"Annots") {
            Ok(a) => a,
            Err(_) => continue,
        };
        let annots_obj = doc
            .dereference(annots_ref)
            .map(|(_, o)| o)
            .unwrap_or(annots_ref);
        let annots = match annots_obj.as_array() {
            Ok(a) => a,
            Err(_) => continue,
        };
        for annot in annots {
            let annot_obj = doc.dereference(annot).map(|(_, o)| o).unwrap_or(annot);
            let annot_dict = match annot_obj.as_dict() {
                Ok(d) => d,
                Err(_) => continue,
            };
            let action_ref = match annot_dict.get(b"A") {
                Ok(a) => a,
                Err(_) => continue,
            };
            let action_obj = doc
                .dereference(action_ref)
                .map(|(_, o)| o)
                .unwrap_or(action_ref);
            let action_dict = match action_obj.as_dict() {
                Ok(d) => d,
                Err(_) => continue,
            };
            let uri_obj = match action_dict.get(b"URI") {
                Ok(o) => o,
                Err(_) => continue,
            };
            let uri_bytes = match uri_obj.as_str() {
                Ok(s) => s,
                Err(_) => continue,
            };
            let uri = decode_pdf_string(uri_bytes);
            if uri.contains("doi.org/") {
                if let Some(doi) = find_doi(&uri) {
                    return Some(doi);
                }
            }
        }
    }
    None
}

fn find_arxiv_id(text: &str) -> Option<String> {
    let re = Regex::new(r"(?i)\barXiv:\s*(\d{4}\.\d{4,5}(?:v\d+)?|[a-z\-]+/\d{7})\b").ok()?;
    let mat = re.captures(text)?;
    Some(mat.get(1)?.as_str().to_string())
}

pub(crate) fn find_isbn(text: &str) -> Option<String> {
    let re = Regex::new(r"(?:97[89][0-9\-]{10,17}|\b[0-9][0-9\-]{8,14}[0-9Xx]\b)").ok()?;
    for mat in re.find_iter(text) {
        let cleaned: String = mat
            .as_str()
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x')
            .collect();
        if (cleaned.len() == 13 || cleaned.len() == 10) && is_valid_isbn(&cleaned) {
            return Some(cleaned.to_uppercase());
        }
    }
    None
}

fn is_valid_isbn(isbn: &str) -> bool {
    let digits: Vec<char> = isbn
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    match digits.len() {
        13 => {
            if !digits[..12].iter().all(|c| c.is_ascii_digit()) {
                return false;
            }
            let mut sum = 0u32;
            for (i, c) in digits[..12].iter().enumerate() {
                let d = c.to_digit(10).unwrap_or(0);
                sum += if i % 2 == 0 { d } else { d * 3 };
            }
            let check = (10 - (sum % 10)) % 10;
            digits[12].to_digit(10) == Some(check)
        }
        10 => {
            let mut sum = 0u32;
            for (i, c) in digits[..9].iter().enumerate() {
                if !c.is_ascii_digit() {
                    return false;
                }
                sum += (10 - i as u32) * c.to_digit(10).unwrap_or(0);
            }
            let check = digits[9];
            let check_val = if check == 'X' || check == 'x' {
                10
            } else {
                match check.to_digit(10) {
                    Some(v) => v,
                    None => return false,
                }
            };
            (sum + check_val).is_multiple_of(11)
        }
        _ => false,
    }
}

fn find_issn(text: &str) -> Option<String> {
    let re = Regex::new(r"\b\d{4}-?\d{3}[\dX]\b").ok()?;
    re.find(text).map(|m| {
        let raw = m.as_str();
        raw.replace('-', "")
    })
}

fn find_pmid(text: &str) -> Option<String> {
    let re = Regex::new(r"(?i)\bPMID[:\s]+(\d{6,9})\b").ok()?;
    let mat = re.captures(text)?;
    Some(mat.get(1)?.as_str().to_string())
}

fn extract_title(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let candidate = trimmed.trim_start_matches('#').trim();
        if candidate.len() <= 10 || candidate.len() >= 300 {
            continue;
        }
        if !is_usable_title(candidate) {
            continue;
        }
        // Join consecutive heading lines: PDF text extraction often splits a
        // multi-line title into several "# ..." lines separated by blanks.
        // Only lines that continue the sentence (start with a lowercase
        // word) are joined; a new capitalized heading (author, section)
        // terminates the title.
        let mut joined = candidate.to_string();
        let mut j = i + 1;
        while j < lines.len() {
            let next = lines[j].trim();
            if next.is_empty() {
                j += 1;
                continue;
            }
            if !next.starts_with('#') {
                break;
            }
            let next_candidate = next.trim_start_matches('#').trim();
            if next_candidate.is_empty() || next_candidate.len() >= 300 {
                break;
            }
            let first_alpha = next_candidate.chars().find(|c| c.is_alphabetic());
            if !matches!(first_alpha, Some(c) if c.is_lowercase()) {
                break;
            }
            joined.push(' ');
            joined.push_str(next_candidate);
            j += 1;
        }
        let cleaned = strip_markup(&joined);
        let stripped = cleaned.trim_matches('*').trim();
        let upper = stripped.chars().filter(|c| c.is_uppercase()).count();
        let total = stripped.chars().filter(|c| c.is_alphabetic()).count();
        let meaningful = stripped.chars().filter(|c| !c.is_whitespace()).count();
        if total == 0 {
            continue;
        }
        let ratio = upper as f64 / total as f64;
        let title_case = ratio >= 0.1
            && meaningful > 0
            && total * 10 > meaningful * 6
            && is_title_case_line(stripped);
        // Sentence-style titles ("The application of direct smelting of gold
        // concentrates") pass when they carry an article/preposition and are
        // long enough to be a real title rather than a stray phrase.
        let lower = stripped.to_lowercase();
        let sentence_style = ratio < 0.5
            && stripped.chars().count() >= 20
            && (lower.contains(" of ")
                || lower.contains(" the ")
                || lower.contains(" and ")
                || lower.contains(" in "))
            && stripped.chars().filter(|c| c.is_alphabetic()).count() as f64
                / meaningful.max(1) as f64
                >= 0.7;
        if ratio > 0.3 || title_case || sentence_style {
            return Some(stripped.to_string());
        }
    }
    None
}

/// Remove markdown/HTML markup leftovers from extracted text: emphasis
/// markers, underline tags, and HTML entities.
fn strip_markup(s: &str) -> String {
    let mut out = s.replace("<u>", "").replace("</u>", "");
    out = out.replace("&lowast;", "*").replace("&ast;", "*");
    out = out
        .replace("&tnqh_x201C;", "\u{201c}")
        .replace("&tnqh_x201D;", "\u{201d}");
    out = out.replace("&quot;", "\"").replace("&amp;", "&");
    out
}

/// True when at least half of a line's alphabetic words start with an
/// uppercase letter, which is the signature of a Title-Case heading.
/// Lowercase function words such as "of" and "the" are tolerated.
fn is_title_case_line(line: &str) -> bool {
    let mut words = 0usize;
    let mut capped = 0usize;
    for word in line.split_whitespace() {
        let first = word.chars().find(|c| c.is_alphabetic());
        let Some(first) = first else { continue };
        words += 1;
        if first.is_uppercase() {
            capped += 1;
        }
    }
    words > 0 && capped * 2 >= words
}

/// True when a line looks like a journal running head rather than a paper
/// title: placeholder volume/issue/page values ("Vol. x", "No. x",
/// "xxxx") or a journal-name header wrapped in asterisks.
fn is_running_head(s: &str) -> bool {
    let trimmed = s.trim();
    let lower = trimmed.to_lowercase();
    let placeholder = lower.contains("vol. x")
        || lower.contains("vol.xx")
        || lower.contains("no. x")
        || lower.contains("no.xx")
        || lower.contains("xxxx")
        || lower.contains("pp. x")
        || lower.contains("20xx")
        || lower.contains("200x");
    if placeholder {
        return true;
    }
    let inner = trimmed.trim_matches('*').trim();
    let words: Vec<&str> = inner.split_whitespace().collect();
    if words.len() < 3 || !trimmed.starts_with('*') || !trimmed.ends_with('*') {
        return false;
    }
    let inner_lower = inner.to_lowercase();
    // "Int. J. Environment and Pollution, Vol. x, No. x, xxxx" style header.
    inner_lower.starts_with("int. j.")
        || inner_lower.starts_with("j. ")
        || inner_lower.starts_with("journal of")
}

/// True when a line looks like an affiliation/author/boilerplate fragment
/// rather than a paper title: contact details, institution headings,
/// continuation lines, copyright notices, or short date lines.
fn is_affiliation_like(s: &str) -> bool {
    let lower = s.to_lowercase();
    if lower.contains('@') || lower.contains("e-mail") || lower.contains("email:") {
        return true;
    }
    if lower.contains("copyright") || lower.contains("all rights reserved") {
        return true;
    }
    if s.trim().ends_with(',') {
        return true;
    }
    for prefix in [
        "university of ",
        "united nations ",
        "department of ",
        "ministry of ",
        "institute of ",
        "school of ",
        "college of ",
        "national ",
        "government of ",
    ] {
        if lower.starts_with(prefix) {
            return true;
        }
    }
    let words = s.split_whitespace().count();
    let digits = s.chars().filter(|c| c.is_ascii_digit()).count();
    words <= 3 && digits >= 4
}

/// True when a string plausibly names a journal or publication: short,
/// mostly alphabetic, and NOT a comma-separated list of person names (the
/// PDF Info /Subject or XMP fields sometimes carry author lists or whole
/// abstracts instead).
fn is_plausible_journal(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.len() > 120 {
        return false;
    }
    let comma_parts: Vec<&str> = trimmed.split(',').map(str::trim).collect();
    if comma_parts.len() >= 3 {
        let name_like = comma_parts.iter().filter(|p| {
            let words: Vec<&str> = p.split_whitespace().collect();
            words.len() <= 4
                && words
                    .iter()
                    .filter(|w| {
                        let mut cs = w.chars();
                        matches!(cs.next(), Some(c) if c.is_uppercase())
                    })
                    .count()
                    * 2
                    >= words.len()
        });
        if name_like.count() * 2 >= comma_parts.len() {
            return false;
        }
    }
    // Author lists sometimes join the last name with " and " instead of a
    // comma ("Alice Smith, Bob Jones and Carol Lee").
    if trimmed.contains(" and ") && comma_parts.len() >= 2 {
        return false;
    }
    let alpha = trimmed.chars().filter(|c| c.is_alphabetic()).count();
    let meaningful = trimmed.chars().filter(|c| !c.is_whitespace()).count();
    meaningful > 0 && alpha * 2 >= meaningful
}

/// Reject title candidates that are PDF-corruption artifacts or otherwise
/// unusable: Word-file leftovers, XOR/font-encoded garbage, binary or
/// control-char content, markdown-heading leftovers, journal running
/// heads, and affiliation/boilerplate fragments.
fn is_usable_title(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let lower = s.to_lowercase();
    if lower.contains("microsoft word") || lower.contains(".doc") || lower.contains("%pdf") {
        return false;
    }
    if s.starts_with('#') {
        return false;
    }
    if s.chars().any(|c| c == '\u{0}' || c.is_control()) {
        return false;
    }
    // HTML entity leftovers like "&lowast;" or "&tnqh_x201C;" indicate the
    // extractor saw markup entities, not a real title.
    if s.contains('&') && s.contains(';') {
        let entity_re = Regex::new(r"&[a-zA-Z#][a-zA-Z0-9#;]{1,16};").unwrap();
        if entity_re.is_match(s) {
            return false;
        }
    }
    if is_running_head(s) || is_affiliation_like(s) {
        return false;
    }
    let alpha = s.chars().filter(|c| c.is_alphabetic()).count();
    let meaningful = s.chars().filter(|c| !c.is_whitespace()).count();
    meaningful > 0 && alpha * 2 >= meaningful
}

/// Decode a PDF string with UTF-16 detection: a BOM or an even-length,
/// NUL-dense pattern with mostly printable content selects UTF-16LE/BE;
/// then valid UTF-8; then latin-1 (ISO-8859-1) so bytes like 0xE9 become
/// 'é' instead of U+FFFD; finally a lossy UTF-8 replacement.
fn decode_pdf_string(bytes: &[u8]) -> String {
    if bytes.len() < 4 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(bytes, false);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(bytes, true);
    }
    if bytes.len().is_multiple_of(2) {
        let even_zeros = bytes.iter().step_by(2).filter(|b| **b == 0).count();
        let odd_zeros = bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count();
        if even_zeros * 2 >= odd_zeros && even_zeros * 2 >= bytes.len() / 4 {
            return decode_utf16(bytes, false);
        }
        if odd_zeros * 2 >= even_zeros && odd_zeros * 2 >= bytes.len() / 4 {
            return decode_utf16(bytes, true);
        }
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    // Not valid UTF-8: decode as latin-1 (each byte maps to U+00xx). Guard
    // against binary garbage: prefer bytes in the printable extended range
    // (0xA0-0xFF) and treat C1 controls (0x80-0x9F) as suspicious.
    let high_latin = bytes.iter().filter(|b| **b >= 0xA0).count();
    let c1 = bytes.iter().filter(|b| (0x80..0xA0).contains(*b)).count();
    if high_latin > 0 && c1 * 2 <= high_latin {
        return bytes.iter().map(|&b| b as char).collect();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let start = if bytes.starts_with(&[0xFE, 0xFF]) || bytes.starts_with(&[0xFF, 0xFE]) {
        2
    } else {
        0
    };
    let units: Vec<u16> = bytes[start..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|chunk| {
            if little_endian {
                u16::from_le_bytes(*chunk)
            } else {
                u16::from_be_bytes(*chunk)
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

fn extract_author_from_filename(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    let re = Regex::new(r"^([A-Z][a-z]+)").ok()?;
    let cap = re.captures(stem)?;
    let name = cap.get(1)?.as_str().to_string();
    if name.len() >= 2 && name.len() <= 30 {
        Some(name)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_doi() {
        assert_eq!(
            find_doi("DOI 10.1234/abc.def123").as_deref(),
            Some("10.1234/abc.def123")
        );
        assert_eq!(
            find_doi("doi:10.1234/56789/xyz.0").as_deref(),
            Some("10.1234/56789/xyz.0")
        );
        assert_eq!(find_doi("No DOI here."), None);
    }

    #[test]
    fn test_sanitize_doi_strips_trailing_punct() {
        assert_eq!(sanitize_doi("10.1234/abc."), "10.1234/abc");
        assert_eq!(sanitize_doi("10.1234/abc/"), "10.1234/abc");
    }

    #[test]
    fn test_find_arxiv_id() {
        assert_eq!(
            find_arxiv_id("arXiv:2301.12345").as_deref(),
            Some("2301.12345")
        );
        assert_eq!(
            find_arxiv_id("arXiv:2301.12345v3").as_deref(),
            Some("2301.12345v3")
        );
        assert_eq!(find_arxiv_id("No arXiv ID."), None);
    }

    #[test]
    fn test_find_isbn() {
        let text = "ISBN 978-0-306-40615-7";
        assert_eq!(find_isbn(text).as_deref(), Some("9780306406157"));
        assert_eq!(find_isbn("978-0-306-40615-8"), None);
    }

    #[test]
    fn test_is_valid_isbn() {
        assert!(is_valid_isbn("9780306406157"));
        assert!(!is_valid_isbn("9780306406158"));
        assert!(is_valid_isbn("0306406152"));
        assert!(!is_valid_isbn("0306406153"));
    }

    #[test]
    fn test_find_issn() {
        let text = "ISSN 1234-5678";
        assert_eq!(find_issn(text).as_deref(), Some("12345678"));
    }

    #[test]
    fn test_find_pmid() {
        assert_eq!(find_pmid("PMID: 38123456").as_deref(), Some("38123456"));
        assert_eq!(find_pmid("PMID:38123456").as_deref(), Some("38123456"));
        assert_eq!(find_pmid("No PMID"), None);
    }

    #[test]
    fn test_parse_pdf_date() {
        assert_eq!(
            parse_pdf_date("D:20240315120000Z").as_deref(),
            Some("2024-03-15")
        );
        assert_eq!(parse_pdf_date("no match"), None);
    }

    #[test]
    fn test_split_iso_date() {
        assert_eq!(
            split_iso_date("2024-03-15"),
            (Some(2024), Some(3), Some(15))
        );
        assert_eq!(split_iso_date("2024/03"), (Some(2024), Some(3), None));
        assert_eq!(split_iso_date("2024"), (Some(2024), None, None));
        assert_eq!(split_iso_date(""), (None, None, None));
    }

    #[test]
    fn test_make_iso_date() {
        assert_eq!(make_iso_date(Some(2024), Some(3), Some(15)), "2024-03-15");
        assert_eq!(make_iso_date(Some(2024), Some(3), None), "2024-03");
        assert_eq!(make_iso_date(Some(2024), None, None), "2024");
        assert_eq!(make_iso_date(None, None, None), "");
    }

    #[test]
    fn test_month_from_name() {
        assert_eq!(month_from_name("3"), Some(3));
        assert_eq!(month_from_name("Mar"), Some(3));
        assert_eq!(month_from_name("march"), Some(3));
        assert_eq!(month_from_name("December"), Some(12));
        assert_eq!(month_from_name("invalid"), None);
    }

    #[test]
    fn test_normalize_language() {
        assert_eq!(normalize_language("en").as_deref(), Some("en"));
        assert_eq!(normalize_language("eng").as_deref(), Some("en"));
        assert_eq!(normalize_language("fra").as_deref(), Some("fr"));
        assert_eq!(normalize_language("deu").as_deref(), Some("de"));
        assert_eq!(normalize_language("unknown"), Some("unknown".to_string()));
        assert_eq!(normalize_language(""), None);
    }

    #[test]
    fn test_extract_title_heuristic() {
        let text = "
some lowercase text
A REAL TITLE GOES HERE WITH CAPS
more lowercase
";
        assert_eq!(
            extract_title(text).as_deref(),
            Some("A REAL TITLE GOES HERE WITH CAPS")
        );
    }

    #[test]
    fn test_extract_title_short_lines() {
        let text = "Hi\nNo\nA REAL TITLE GOES HERE WITH CAPS\n";
        assert_eq!(
            extract_title(text).as_deref(),
            Some("A REAL TITLE GOES HERE WITH CAPS")
        );
    }

    #[test]
    fn test_extract_author_from_filename() {
        let path = Path::new("Smith2024_attention.pdf");
        assert_eq!(extract_author_from_filename(path).as_deref(), Some("Smith"));
        let path = Path::new("paper.pdf");
        assert_eq!(extract_author_from_filename(path), None);
    }

    #[test]
    fn test_extract_title_accepts_title_case_lines() {
        let text = "
some lowercase text
The Importance of Mineralogical Knowledge in the Sustainability of Artisanal Gold Mining
more lowercase
";
        assert_eq!(
            extract_title(text).as_deref(),
            Some("The Importance of Mineralogical Knowledge in the Sustainability of Artisanal Gold Mining")
        );
    }

    #[test]
    fn test_extract_title_skips_lowercase_and_garbage() {
        let text = "just lowercase filler\n";
        assert_eq!(extract_title(text), None);
        let text = "The Importance of Mineralogical Knowledge in the Sustainability of Artisanal Gold Mining\n";
        assert_eq!(
            extract_title(text).as_deref(),
            Some("The Importance of Mineralogical Knowledge in the Sustainability of Artisanal Gold Mining")
        );
    }

    #[test]
    fn test_is_usable_title_rejects_corruption() {
        assert!(!is_usable_title("Microsoft Word - surinamerep-nomap.doc"));
        assert!(!is_usable_title(
            "Microsoft Word - IJEP 0_0_ 11 Amankwah et al..doc"
        ));
        assert!(!is_usable_title("*5HVRXUFHV 3ROLF\\ 96 (2024) 105235*"));
        assert!(!is_usable_title("%PDF-1.4"));
        assert!(!is_usable_title("|wt. %|Mk17|Mk14a|Mk14b|Mk106|SC1|SC78a|"));
        assert!(!is_usable_title("with\u{0}nul\u{0}bytes"));
        assert!(!is_usable_title("# A Deterministic Paper"));
        assert!(!is_usable_title(""));
    }

    #[test]
    fn test_is_usable_title_accepts_real_titles() {
        assert!(is_usable_title(
            "Gold Characterization Of The San Luis Alta Mine, Ayacucho, Perú"
        ));
        assert!(is_usable_title(
            "The Importance of Mineralogical Knowledge in the Sustainability of Artisanal Gold Mining: A Mid-South Peru Case"
        ));
        assert!(is_usable_title("Resources Policy 96 (2024) 105235"));
        assert!(is_usable_title("The politics of artisanal small-scale gold mining (ASM) in the Akyem Abuakwa Traditional Area of Ghana"));
        assert!(is_usable_title("Artisanal and small-scale gold mining governance and cross-sectoral policy coherence in Ghana"));
    }

    #[test]
    fn test_is_running_head_rejects_journal_headers() {
        assert!(is_running_head(
            "*Int. J. Environment and Pollution, Vol. x, No. x, xxxx*"
        ));
        assert!(is_running_head(
            "*Int. J. Environment and Pollution, Vol. x*"
        ));
        assert!(is_running_head("*Journal of Testing, Vol. x, No. x*"));
        assert!(is_running_head("Some Title Vol. x No. x"));
        assert!(is_running_head("*Int. J. of Research*"));
        assert!(!is_running_head(
            "*The application of direct smelting of gold concentrates*"
        ));
        assert!(!is_running_head(
            "The politics of artisanal small-scale gold mining (ASM) in the Akyem Abuakwa Traditional Area of Ghana"
        ));
        assert!(!is_running_head("Gold and Gold mining"));
        assert!(!is_running_head(""));
    }

    #[test]
    fn test_is_plausible_journal_rejects_name_lists() {
        assert!(!is_plausible_journal(
            "Pura Alfonso, Elsa Ccolqque, Maite Garcia-Valles, Roger Gaona, Arnau Martínez"
        ));
        assert!(!is_plausible_journal(
            "Giovanna Monique Alelvan, Jos\u{e9} Wilson dos Santos Ferreira, Mich\u{e9}le Dal To\u{e9} Casagrande and Nilo Cesar Consoli"
        ));
        assert!(!is_plausible_journal(
            "Recent events involving the rupture of tailings dams in Brazil have motivated the search for alternatives to incorporate the material into the production chain. At the same time, the consumption of raw materials by the civil construction sector is high, requiring the incorporation of alternative materials to achieve sustainable development. Thus, this paper proposes a new construction material based on the mechanical and microstructural behavior of polymer-stabilized and fiber-reinforced gold ore tailings composites. Unconfined Compressive Strength tests were performed on different polymer contents (6% and 9%), dry unit weights (1.7 g/cm2 and 1.8 g/cm2), and curing periods (7 and 28 days), according to 2K Experimental Design. Microstructural tests were performed using X-ray Diffraction, X-ray Fluorescence Spectrometry, Optical Microscopy, Scanning Electron Microscopy, and X-ray Micro-Computed Tomography. The results demonstrate that adding polymer increased tailings mechanical behaviors by forming packages with the lamellar particle, which was observed in microstructural tests. The polymeric composites brittle behavior was improved using fiber insertion, leading to an increase of the strain energy absorption capacity. The polymer-stabilized and fiber-reinforced gold ore tailings composites demonstrated its potential as a construction material, especially in landfill structures, tailings stockpiles, and paving base layers. The association of mechanical and microstructural analysis established a new understanding of the effect of the stabilizer and the reinforcement."
        ));
        assert!(is_plausible_journal("Resources Policy"));
        assert!(is_plausible_journal(
            "International Journal of Environment and Pollution"
        ));
        assert!(is_plausible_journal("Environmental Pollution"));
    }

    #[test]
    fn test_extract_title_skips_running_head_picks_sentence_title() {
        let text = "\n*Int. J. Environment and Pollution, Vol. x, No. x, xxxx*\nUniversity of Mines and Technology,\nP.O. Box 237, Tarkwa, Ghana E-mail: rkamankwah@umat.edu.gh\n*The application of direct smelting of gold concentrates*\nmore body text here\n";
        assert_eq!(
            extract_title(text).as_deref(),
            Some("The application of direct smelting of gold concentrates")
        );
    }

    #[test]
    fn test_extract_title_joins_multiline_headings() {
        // PDF text extraction splits multi-line titles into several
        // "# ..." heading lines separated by blanks; they must be joined
        // into one title, markup stripped, and a new capitalized heading
        // (author line) must terminate the join.
        let text = "# The application of direct smelting of gold concentrates as an alternative to mercury\n\n# amalgamation in small-scale gold mining <u>operations in Ghana</u>\n\n# R.K. Amankwah*\n\nBody text here.\n";
        assert_eq!(
            extract_title(text).as_deref(),
            Some(
                "The application of direct smelting of gold concentrates as an alternative to mercury amalgamation in small-scale gold mining operations in Ghana"
            )
        );
    }

    #[test]
    fn test_decode_pdf_string_utf16() {
        let be: Vec<u8> = "Gold"
            .encode_utf16()
            .flat_map(|u| u.to_be_bytes())
            .collect();
        let mut bom_be = vec![0xFE, 0xFF];
        bom_be.extend_from_slice(&be);
        assert_eq!(decode_pdf_string(&bom_be), "Gold");
        let mut bom_le = vec![0xFF, 0xFE];
        for u in "Pura Alfonso".encode_utf16() {
            bom_le.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_pdf_string(&bom_le), "Pura Alfonso");
        assert_eq!(decode_pdf_string(b"plain utf8 title"), "plain utf8 title");
        assert_eq!(decode_pdf_string(b"short"), "short");
    }

    #[test]
    fn test_decode_pdf_string_detects_bomless_utf16le() {
        let mut raw = Vec::new();
        for u in "Gold Characterization Of The San Luis Alta Mine".encode_utf16() {
            raw.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(
            decode_pdf_string(&raw),
            "Gold Characterization Of The San Luis Alta Mine"
        );
    }

    #[test]
    fn test_decode_pdf_string_keeps_utf8_with_high_bytes() {
        assert_eq!(decode_pdf_string("García-Valle".as_bytes()), "García-Valle");
        assert_eq!(
            decode_pdf_string(b"\x80\x99invalid utf16ish bytes"),
            "\u{fffd}\u{fffd}invalid utf16ish bytes"
        );
        assert_eq!(
            decode_pdf_string(b"m\xe9lange de lettres"),
            "m\u{e9}lange de lettres"
        );
    }

    #[test]
    fn test_decode_pdf_string_latin1() {
        // Latin-1 accented names from PDF Info dicts (e.g. /Author).
        assert_eq!(
            decode_pdf_string(b"Jos\xe9 Wilson dos Santos Ferreira"),
            "Jos\u{e9} Wilson dos Santos Ferreira"
        );
        assert_eq!(
            decode_pdf_string(b"Mich\xe9le Dal To\xe9 Casagrande"),
            "Mich\u{e9}le Dal To\u{e9} Casagrande"
        );
        // UTF-8 content must be untouched.
        assert_eq!(decode_pdf_string("Café au lait".as_bytes()), "Café au lait");
    }

    #[test]
    fn test_title_from_text_prefers_usable_over_first_line() {
        let text = "\nA REAL TITLE GOES HERE WITH CAPS\nsome lowercase line";
        assert_eq!(title_from_text(text), "A REAL TITLE GOES HERE WITH CAPS");
        let text = "\n*5HVRXUFHV 3ROLF\\ 96 (2024) 105235*\n# markdown heading";
        assert_eq!(title_from_text(text), "markdown heading");
        let text = "\n# A Deterministic Paper\n\nBody text";
        assert_eq!(title_from_text(text), "A Deterministic Paper");
    }

    #[test]
    fn test_title_from_text_rejects_garbage_and_uses_first_line() {
        let text = "Microsoft Word - surinamerep-nomap.doc\nReport\nprepared by";
        assert_eq!(title_from_text(text), "Report");
    }

    // ── schema validation ────────────────────────────────────────────────

    #[test]
    fn empty_paper_meta_serializes_to_valid_v1_schema() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let json = serde_json::to_value(&meta).unwrap();
        assert!(validate_against_v1_schema(&json).is_ok());
    }

    #[test]
    fn populated_meta_serializes_to_valid_v1_schema() {
        let mut p = PaperMeta::empty_with_title("A Paper");
        p.authors = vec!["Jane Doe".into()];
        p.journal = Some("Nature".into());
        p.doi = Some("10.1000/example".into());
        p.isbn = Some("9780306406157".into());
        p.topics = vec!["rust".into()];
        p.date = Some("2024-03-15".into());
        let mut meta: CanonicalMetadata = p.into();
        meta.provenance.insert(
            "title".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "test".into(),
            },
        );
        populate_type_specific(&mut meta);
        let json = serde_json::to_value(&meta).unwrap();
        assert!(validate_against_v1_schema(&json).is_ok());
    }

    #[test]
    fn schema_validation_rejects_missing_field() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let mut json = serde_json::to_value(&meta).unwrap();
        json.as_object_mut().unwrap().remove("title");
        assert!(validate_against_v1_schema(&json).is_err());
    }

    #[test]
    fn schema_validation_rejects_additional_property() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let mut json = serde_json::to_value(&meta).unwrap();
        json.as_object_mut()
            .unwrap()
            .insert("unexpected".into(), serde_json::Value::Null);
        assert!(validate_against_v1_schema(&json).is_err());
    }

    #[test]
    fn schema_validation_rejects_bad_source_type() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let mut json = serde_json::to_value(&meta).unwrap();
        json.as_object_mut().unwrap().insert(
            "source_type".into(),
            serde_json::Value::String("magazine".into()),
        );
        assert!(validate_against_v1_schema(&json).is_err());
    }

    #[test]
    fn schema_validation_rejects_bad_creator_role() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let mut json = serde_json::to_value(&meta).unwrap();
        json.as_object_mut().unwrap().insert(
            "creators".into(),
            serde_json::json!([{ "name": "X", "role": "illustrator" }]),
        );
        assert!(validate_against_v1_schema(&json).is_err());
    }

    #[test]
    fn schema_validation_rejects_bad_identifier_kind() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let mut json = serde_json::to_value(&meta).unwrap();
        json.as_object_mut().unwrap().insert(
            "identifiers".into(),
            serde_json::json!([{ "kind": "orcid", "value": "0000" }]),
        );
        assert!(validate_against_v1_schema(&json).is_err());
    }

    #[test]
    fn schema_validation_rejects_wrong_version() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let mut json = serde_json::to_value(&meta).unwrap();
        json.as_object_mut()
            .unwrap()
            .insert("schema_version".into(), serde_json::Value::from(2u32));
        assert!(validate_against_v1_schema(&json).is_err());
    }

    #[test]
    fn to_validated_json_round_trips() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        let json = to_validated_json(&meta).unwrap();
        let parsed: CanonicalMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, meta);
    }

    #[test]
    fn all_25_document_types_serialize_to_valid_v1_schema() {
        for dt in DocumentType::ALL {
            let mut meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
            meta.source_type = Some(dt.key().to_string());
            let json = serde_json::to_value(&meta).unwrap();
            assert!(
                validate_against_v1_schema(&json).is_ok(),
                "type {} failed v1 validation",
                dt.key()
            );
        }
    }

    #[test]
    fn schema_validation_rejects_legacy_source_type() {
        let meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        for legacy in ["journal-article", "thesis", "webpage", "patent"] {
            let mut json = serde_json::to_value(&meta).unwrap();
            json.as_object_mut().unwrap().insert(
                "source_type".into(),
                serde_json::Value::String(legacy.into()),
            );
            assert!(
                validate_against_v1_schema(&json).is_err(),
                "legacy type {legacy} should be rejected"
            );
        }
    }

    #[test]
    fn schema_validation_accepts_source_type_raw() {
        let mut meta: CanonicalMetadata = PaperMeta::empty_with_title("Title").into();
        meta.source_type = Some("article".to_string());
        meta.source_type_raw = Some("journal-article".to_string());
        let json = serde_json::to_value(&meta).unwrap();
        assert!(validate_against_v1_schema(&json).is_ok());
    }
}
