use std::sync::Arc;

use async_trait::async_trait;
use nib_etl::metadata::{CanonicalMetadata, Creator, CreatorRole, FieldProvenance};
use reqwest::Client;
use serde::Deserialize;

use super::{AcademicProvider, LookupQuery};
use crate::error::EnrichError;
use crate::normalize::{
    normalize_arxiv_id, normalize_doi, normalize_pmcid, normalize_pmid, normalize_source_type,
    page_count_from_range, sync_identifiers,
};
use crate::rate_limiter::{CircuitBreaker, TokenBucket};

pub struct SemanticScholarProvider {
    rate_limiter: Arc<TokenBucket>,
    circuit_breaker: Arc<CircuitBreaker>,
    api_key: Option<String>,
}

impl SemanticScholarProvider {
    pub fn new(
        rate_limiter: Arc<TokenBucket>,
        circuit_breaker: Arc<CircuitBreaker>,
        api_key: Option<String>,
    ) -> Self {
        Self {
            rate_limiter,
            circuit_breaker,
            api_key,
        }
    }
}

#[async_trait]
impl AcademicProvider for SemanticScholarProvider {
    fn name(&self) -> &'static str {
        "semantic_scholar"
    }

    fn rank(&self) -> i32 {
        4
    }

    async fn lookup(
        &self,
        client: &Client,
        query: &LookupQuery,
    ) -> Result<Option<CanonicalMetadata>, EnrichError> {
        if !self.circuit_breaker.allow() {
            return Ok(None);
        }

        self.rate_limiter.acquire().await;

        let fields = "title,abstract,authors,year,venue,externalIds,openAccessPdf,fieldsOfStudy,publicationDate,journal,citationCount,publicationTypes,tldr";

        let url = if let Some(ref doi) = query.doi {
            let encoded: String = url::form_urlencoded::byte_serialize(doi.as_bytes()).collect();
            format!(
                "https://api.semanticscholar.org/graph/v1/paper/DOI:{}?fields={}",
                encoded, fields
            )
        } else if let Some(ref arxiv) = query.arxiv_id {
            let clean = normalize_arxiv_id(arxiv);
            format!(
                "https://api.semanticscholar.org/graph/v1/paper/ARXIV:{}?fields={}",
                clean, fields
            )
        } else if let Some(ref pmid) = query.pmid {
            let clean = normalize_pmid(pmid);
            format!(
                "https://api.semanticscholar.org/graph/v1/paper/PMID:{}?fields={}",
                clean, fields
            )
        } else if let Some(ref title) = query.title {
            let encoded: String = url::form_urlencoded::byte_serialize(title.as_bytes()).collect();
            format!(
                "https://api.semanticscholar.org/graph/v1/paper/search?query={}&limit=1&fields={}",
                encoded, fields
            )
        } else {
            return Ok(None);
        };

        let mut req = client.get(&url);
        if let Some(ref key) = self.api_key {
            req = req.header("x-api-key", key);
        }

        let resp = req.send().await;

        match resp {
            Ok(r) => {
                if r.status() == 429 {
                    self.circuit_breaker.record_429();
                    return Err(EnrichError::RateLimited {
                        provider: "semantic_scholar",
                    });
                }
                if !r.status().is_success() {
                    return Ok(None);
                }
                self.circuit_breaker.record_success();

                let body = r.text().await.map_err(EnrichError::Http)?;
                if query.doi.is_some() || query.arxiv_id.is_some() || query.pmid.is_some() {
                    let dto: S2PaperDTO = serde_json::from_str(&body)?;
                    Ok(parse_semantic_scholar_dto(&dto))
                } else {
                    #[derive(Deserialize)]
                    struct S2SearchResponse {
                        data: Option<Vec<S2PaperDTO>>,
                    }
                    if let Ok(search) = serde_json::from_str::<S2SearchResponse>(&body) {
                        if let Some(first) = search.data.and_then(|d| d.into_iter().next()) {
                            return Ok(parse_semantic_scholar_dto(&first));
                        }
                    }
                    if let Ok(dto) = serde_json::from_str::<S2PaperDTO>(&body) {
                        return Ok(parse_semantic_scholar_dto(&dto));
                    }
                    Ok(None)
                }
            }
            Err(e) => Err(EnrichError::Http(e)),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct S2PaperDTO {
    pub title: Option<String>,
    #[serde(rename = "abstract")]
    pub abstract_text: Option<String>,
    pub year: Option<i32>,
    pub venue: Option<String>,
    #[serde(rename = "publicationDate")]
    pub publication_date: Option<String>,
    #[serde(rename = "citationCount")]
    pub citation_count: Option<i32>,
    #[serde(default)]
    pub authors: Vec<S2AuthorDTO>,
    #[serde(rename = "externalIds")]
    pub external_ids: Option<S2ExternalIdsDTO>,
    pub journal: Option<S2JournalDTO>,
    #[serde(rename = "openAccessPdf")]
    pub open_access_pdf: Option<S2OpenAccessPdfDTO>,
    #[serde(rename = "fieldsOfStudy", default)]
    pub fields_of_study: Vec<String>,
    #[serde(rename = "publicationTypes", alias = "PublicationTypes", default)]
    pub publication_types: Vec<String>,
    pub tldr: Option<S2TldrDTO>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct S2AuthorDTO {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct S2ExternalIdsDTO {
    #[serde(rename = "DOI")]
    pub doi: Option<String>,
    #[serde(rename = "PubMed")]
    pub pubmed: Option<serde_json::Value>,
    #[serde(rename = "PubMedCentral")]
    pub pubmed_central: Option<serde_json::Value>,
    #[serde(rename = "ArXiv")]
    pub arxiv: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct S2JournalDTO {
    pub name: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct S2OpenAccessPdfDTO {
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct S2TldrDTO {
    pub text: Option<String>,
}

pub fn parse_semantic_scholar_dto(dto: &S2PaperDTO) -> Option<CanonicalMetadata> {
    let title = dto.title.as_deref().unwrap_or("").trim().to_string();
    if title.is_empty() {
        return None;
    }

    let mut meta = nib_codec::empty_canonical_metadata();
    meta.title = title;
    meta.year = dto.year;
    meta.date = dto.publication_date.clone();
    meta.cited_by_count = dto.citation_count;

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

    if let Some(ref ids) = dto.external_ids {
        if let Some(ref d) = ids.doi {
            let clean = normalize_doi(d);
            if !clean.is_empty() {
                meta.doi = Some(clean);
            }
        }
        if let Some(ref p) = ids.pubmed {
            let s = match p {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                _ => String::new(),
            };
            let clean = normalize_pmid(&s);
            if !clean.is_empty() {
                meta.pmid = Some(clean);
            }
        }
        if let Some(ref p) = ids.pubmed_central {
            let s = match p {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                _ => String::new(),
            };
            let clean = normalize_pmcid(&s);
            if !clean.is_empty() {
                meta.pmcid = Some(clean);
            }
        }
        if let Some(ref a) = ids.arxiv {
            let clean = normalize_arxiv_id(a);
            if !clean.is_empty() {
                meta.arxiv_id = Some(clean);
            }
        }
    }

    if let Some(ref j) = dto.journal {
        meta.journal = j.name.clone();
        meta.volume = j.volume.clone();
        meta.issue = j.issue.clone();
        meta.pages = j.pages.clone();
        if let Some(ref p) = j.pages {
            meta.number_of_pages = page_count_from_range(p);
        }
    }

    if let Some(ref v) = dto.venue {
        let trimmed = v.trim();
        if trimmed.contains("Conf") || trimmed.contains("Symp") || trimmed.contains("Workshop") {
            meta.conference_name = Some(trimmed.to_string());
        } else if meta.journal.is_none() && !trimmed.is_empty() {
            meta.journal = Some(trimmed.to_string());
        }
    }

    if let Some(ref oa) = dto.open_access_pdf {
        meta.oa_pdf_url = oa.url.clone();
    }

    for f in &dto.fields_of_study {
        let trimmed = f.trim();
        if !trimmed.is_empty() {
            meta.topics.push(trimmed.to_string());
        }
    }

    if let Some(first_type) = dto.publication_types.first() {
        meta.source_type_raw = Some(first_type.clone());
        let canonical = normalize_source_type(first_type);
        meta.source_type = Some(canonical.to_string());
    }

    if let Some(ref abs) = dto.abstract_text {
        let trimmed = abs.trim();
        if !trimmed.is_empty() {
            meta.abstract_text = Some(trimmed.to_string());
        }
    } else if let Some(ref tldr) = dto.tldr {
        if let Some(ref text) = tldr.text {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                meta.abstract_text = Some(trimmed.to_string());
            }
        }
    }

    sync_identifiers(&mut meta);

    meta.provenance.insert(
        "source_type".to_string(),
        FieldProvenance {
            source: "semantic_scholar".to_string(),
            field: "publicationTypes".to_string(),
        },
    );
    if meta.doi.is_some() {
        meta.provenance.insert(
            "doi".to_string(),
            FieldProvenance {
                source: "semantic_scholar".to_string(),
                field: "externalIds.DOI".to_string(),
            },
        );
    }

    Some(meta)
}
