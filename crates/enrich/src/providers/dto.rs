use nib_etl::metadata::{CanonicalMetadata, Creator, CreatorRole, FieldProvenance};
use serde::Deserialize;
use std::collections::BTreeMap;

use crate::normalize::{
    normalize_arxiv_id, normalize_doi, normalize_isbn, normalize_issn, normalize_language,
    normalize_pmcid, normalize_pmid, normalize_source_type, sync_identifiers,
};

pub use super::dblp::{parse_dblp_dto, DblpHitDTO};
pub use super::google_books::{parse_google_books_dto, GoogleBooksVolumeInfoDTO};
pub use super::pubmed::parse_pubmed_xml;
pub use super::semantic_scholar::{parse_semantic_scholar_dto, S2PaperDTO};

// ---------------------------------------------------------------------------
// 1. OpenAlex DTO & Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexWorkDTO {
    pub title: Option<String>,
    pub publication_year: Option<i32>,
    pub publication_date: Option<String>,
    pub doi: Option<String>,
    #[serde(rename = "type")]
    pub work_type: Option<String>,
    pub language: Option<String>,
    pub is_retracted: Option<bool>,
    pub cited_by_count: Option<i32>,
    #[serde(default)]
    pub authorships: Vec<OpenAlexAuthorship>,
    pub primary_location: Option<OpenAlexPrimaryLocation>,
    pub biblio: Option<OpenAlexBiblio>,
    pub ids: Option<OpenAlexIds>,
    pub best_oa_location: Option<OpenAlexOaLocation>,
    #[serde(default)]
    pub concepts: Vec<OpenAlexConcept>,
    #[serde(default)]
    pub topics: Vec<OpenAlexConcept>,
    pub abstract_inverted_index: Option<BTreeMap<String, Vec<usize>>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexAuthorship {
    pub author: Option<OpenAlexAuthor>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexAuthor {
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexPrimaryLocation {
    pub source: Option<OpenAlexSource>,
    pub landing_page_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexSource {
    pub display_name: Option<String>,
    pub host_organization_name: Option<String>,
    #[serde(default)]
    pub issn: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexBiblio {
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub first_page: Option<String>,
    pub last_page: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexIds {
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub arxiv: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexOaLocation {
    pub pdf_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAlexConcept {
    pub display_name: Option<String>,
}

pub fn reconstruct_openalex_abstract(inverted: &BTreeMap<String, Vec<usize>>) -> String {
    let mut word_positions: Vec<(&str, usize)> = Vec::new();
    for (word, positions) in inverted {
        for &pos in positions {
            word_positions.push((word.as_str(), pos));
        }
    }
    word_positions.sort_by_key(|&(_, pos)| pos);
    let words: Vec<&str> = word_positions.into_iter().map(|(w, _)| w).collect();
    words.join(" ")
}

pub fn parse_openalex_dto(dto: &OpenAlexWorkDTO) -> Option<CanonicalMetadata> {
    let title = dto.title.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() {
        return None;
    }

    let mut meta = nib_codec::empty_canonical_metadata();
    meta.title = title;
    meta.year = dto.publication_year;
    meta.date = dto.publication_date.clone();
    meta.doi = dto.doi.as_deref().map(normalize_doi);
    meta.is_retracted = dto.is_retracted;
    meta.cited_by_count = dto.cited_by_count;
    meta.language = dto.language.as_deref().and_then(normalize_language);
    meta.source_type_raw = dto.work_type.clone();
    if let Some(ref wt) = dto.work_type {
        meta.source_type = Some(normalize_source_type(wt).to_string());
    }

    if let Some(ref inv) = dto.abstract_inverted_index {
        let abs = reconstruct_openalex_abstract(inv);
        if !abs.is_empty() {
            meta.abstract_text = Some(abs);
        }
    }

    for a in &dto.authorships {
        if let Some(ref author) = a.author {
            if let Some(ref name) = author.display_name {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    meta.authors.push(trimmed.to_string());
                    meta.creators.push(Creator {
                        name: trimmed.to_string(),
                        role: CreatorRole::Author,
                    });
                }
            }
        }
    }

    if let Some(ref loc) = dto.primary_location {
        if let Some(ref src) = loc.source {
            meta.journal = src.display_name.clone();
            meta.publisher = src.host_organization_name.clone();
            if let Some(issn) = src.issn.first() {
                meta.issn = Some(normalize_issn(issn));
            }
        }
        meta.url = loc.landing_page_url.clone();
    }

    if let Some(ref bib) = dto.biblio {
        meta.volume = bib.volume.clone();
        meta.issue = bib.issue.clone();
        match (&bib.first_page, &bib.last_page) {
            (Some(f), Some(l)) if !f.is_empty() && !l.is_empty() => {
                meta.pages = Some(format!("{}-{}", f, l));
            }
            (Some(f), _) if !f.is_empty() => {
                meta.pages = Some(f.clone());
            }
            _ => {}
        }
    }

    if let Some(ref ids) = dto.ids {
        if let Some(ref p) = ids.pmid {
            meta.pmid = Some(normalize_pmid(p));
        }
        if let Some(ref p) = ids.pmcid {
            meta.pmcid = Some(normalize_pmcid(p));
        }
        if let Some(ref arx) = ids.arxiv {
            meta.arxiv_id = Some(normalize_arxiv_id(arx));
        }
    }

    if let Some(ref best) = dto.best_oa_location {
        meta.oa_pdf_url = best.pdf_url.clone();
    }

    for c in &dto.concepts {
        if let Some(ref name) = c.display_name {
            meta.topics.push(name.trim().to_string());
        }
    }
    for t in &dto.topics {
        if let Some(ref name) = t.display_name {
            meta.topics.push(name.trim().to_string());
        }
    }

    sync_identifiers(&mut meta);

    for field in &[
        "title",
        "authors",
        "year",
        "doi",
        "journal",
        "volume",
        "issue",
        "pages",
        "publisher",
        "issn",
        "abstract_text",
        "cited_by_count",
        "oa_pdf_url",
        "topics",
        "source_type",
        "source_type_raw",
    ] {
        meta.provenance.insert(
            field.to_string(),
            FieldProvenance {
                source: "openalex".to_string(),
                field: field.to_string(),
            },
        );
    }

    Some(meta)
}

// ---------------------------------------------------------------------------
// 2. CrossRef DTO & Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct CrossRefResponse {
    pub message: Option<CrossRefWorkDTO>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CrossRefWorkDTO {
    #[serde(default)]
    pub title: Vec<String>,
    #[serde(default)]
    pub author: Vec<CrossRefAuthor>,
    #[serde(rename = "container-title", default)]
    pub container_title: Vec<String>,
    pub issued: Option<CrossRefDate>,
    #[serde(rename = "DOI")]
    pub doi: Option<String>,
    pub abstract_text: Option<String>,
    #[serde(rename = "abstract")]
    pub raw_abstract: Option<String>,
    #[serde(default)]
    pub subject: Vec<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub page: Option<String>,
    pub publisher: Option<String>,
    #[serde(rename = "ISSN", default)]
    pub issn: Vec<String>,
    #[serde(rename = "ISBN", default)]
    pub isbn: Vec<String>,
    #[serde(rename = "is-referenced-by-count")]
    pub is_referenced_by_count: Option<i32>,
    pub language: Option<String>,
    #[serde(rename = "type")]
    pub work_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CrossRefAuthor {
    pub given: Option<String>,
    pub family: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CrossRefDate {
    #[serde(rename = "date-parts", default)]
    pub date_parts: Vec<Vec<i32>>,
}

pub fn parse_crossref_dto(dto: &CrossRefWorkDTO) -> Option<CanonicalMetadata> {
    let title = dto.title.first()?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let mut meta = nib_codec::empty_canonical_metadata();
    meta.title = title;

    for a in &dto.author {
        let name = match (&a.given, &a.family, &a.name) {
            (Some(g), Some(f), _) if !g.is_empty() && !f.is_empty() => {
                format!("{} {}", g.trim(), f.trim())
            }
            (_, Some(f), _) if !f.is_empty() => f.trim().to_string(),
            (_, _, Some(n)) if !n.is_empty() => n.trim().to_string(),
            _ => String::new(),
        };
        if !name.is_empty() {
            meta.authors.push(name.clone());
            meta.creators.push(Creator {
                name,
                role: CreatorRole::Author,
            });
        }
    }

    if let Some(j) = dto.container_title.first() {
        meta.journal = Some(j.trim().to_string());
    }

    if let Some(ref issued) = dto.issued {
        if let Some(first_part) = issued.date_parts.first() {
            if let Some(&year) = first_part.first() {
                meta.year = Some(year);
            }
        }
    }

    meta.doi = dto.doi.as_deref().map(normalize_doi);
    meta.volume = dto.volume.clone();
    meta.issue = dto.issue.clone();
    meta.pages = dto.page.clone();
    meta.publisher = dto.publisher.clone();
    meta.cited_by_count = dto.is_referenced_by_count;
    meta.language = dto.language.as_deref().and_then(normalize_language);
    meta.source_type_raw = dto.work_type.clone();
    if let Some(ref wt) = dto.work_type {
        meta.source_type = Some(normalize_source_type(wt).to_string());
    }

    if let Some(issn) = dto.issn.first() {
        meta.issn = Some(normalize_issn(issn));
    }
    if let Some(isbn) = dto.isbn.first() {
        meta.isbn = Some(normalize_isbn(isbn));
    }

    if let Some(abs) = dto.raw_abstract.as_ref().or(dto.abstract_text.as_ref()) {
        meta.abstract_text = Some(abs.trim().to_string());
    }

    for s in &dto.subject {
        meta.topics.push(s.trim().to_string());
    }

    sync_identifiers(&mut meta);

    for field in &[
        "title",
        "authors",
        "year",
        "doi",
        "journal",
        "volume",
        "issue",
        "pages",
        "publisher",
        "issn",
        "isbn",
        "abstract_text",
        "topics",
        "source_type",
        "source_type_raw",
    ] {
        meta.provenance.insert(
            field.to_string(),
            FieldProvenance {
                source: "crossref".to_string(),
                field: field.to_string(),
            },
        );
    }

    Some(meta)
}

// ---------------------------------------------------------------------------
// 3. Open Library DTO & Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct OpenLibraryBookDTO {
    pub title: String,
    #[serde(default)]
    pub authors: Vec<OpenLibraryAuthor>,
    #[serde(default)]
    pub publishers: Vec<OpenLibraryNamed>,
    pub publish_date: Option<String>,
    pub number_of_pages: Option<i32>,
    #[serde(default)]
    pub subjects: Vec<String>,
    #[serde(default)]
    pub publish_places: Vec<String>,
    pub identifiers: Option<OpenLibraryIdentifiers>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenLibraryAuthor {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenLibraryNamed {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenLibraryIdentifiers {
    #[serde(default)]
    pub isbn_13: Vec<String>,
    #[serde(default)]
    pub isbn_10: Vec<String>,
}

pub fn parse_open_library_dto(dto: &OpenLibraryBookDTO) -> Option<CanonicalMetadata> {
    let title = dto.title.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let mut meta = nib_codec::empty_canonical_metadata();
    meta.title = title;
    meta.source_type = Some("book".to_string());
    meta.source_type_raw = Some("book".to_string());

    for a in &dto.authors {
        if let Some(ref name) = a.name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                meta.authors.push(trimmed.to_string());
                meta.creators.push(Creator {
                    name: trimmed.to_string(),
                    role: CreatorRole::Author,
                });
            }
        }
    }

    if let Some(publ) = dto.publishers.first() {
        meta.publisher = publ.name.clone();
    }

    meta.date = dto.publish_date.clone();
    if let Some(ref date_str) = dto.publish_date {
        let re = regex::Regex::new(r"\b(\d{4})\b").unwrap();
        if let Some(caps) = re.captures(date_str) {
            if let Ok(y) = caps[1].parse::<i32>() {
                meta.year = Some(y);
            }
        }
    }

    meta.number_of_pages = dto.number_of_pages;
    if let Some(place) = dto.publish_places.first() {
        meta.place = Some(place.trim().to_string());
    }

    if let Some(ref ids) = dto.identifiers {
        if let Some(isbn13) = ids.isbn_13.first() {
            meta.isbn = Some(normalize_isbn(isbn13));
        } else if let Some(isbn10) = ids.isbn_10.first() {
            meta.isbn = Some(normalize_isbn(isbn10));
        }
    }

    for sub in &dto.subjects {
        meta.topics.push(sub.trim().to_string());
    }

    sync_identifiers(&mut meta);

    for field in &[
        "title",
        "authors",
        "year",
        "date",
        "isbn",
        "publisher",
        "number_of_pages",
        "place",
        "topics",
        "source_type",
        "source_type_raw",
    ] {
        meta.provenance.insert(
            field.to_string(),
            FieldProvenance {
                source: "open_library".to_string(),
                field: field.to_string(),
            },
        );
    }

    Some(meta)
}
