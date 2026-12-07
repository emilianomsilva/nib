use std::sync::Arc;

use async_trait::async_trait;
use nib_etl::metadata::{CanonicalMetadata, Creator, CreatorRole, FieldProvenance};
use reqwest::Client;
use serde::Deserialize;

use super::{AcademicProvider, LookupQuery};
use crate::error::EnrichError;
use crate::normalize::{
    normalize_doi, normalize_isbn, normalize_source_type, page_count_from_range, sync_identifiers,
};
use crate::rate_limiter::{CircuitBreaker, TokenBucket};

pub struct DblpProvider {
    rate_limiter: Arc<TokenBucket>,
    circuit_breaker: Arc<CircuitBreaker>,
}

impl DblpProvider {
    pub fn new(rate_limiter: Arc<TokenBucket>, circuit_breaker: Arc<CircuitBreaker>) -> Self {
        Self {
            rate_limiter,
            circuit_breaker,
        }
    }
}

#[async_trait]
impl AcademicProvider for DblpProvider {
    fn name(&self) -> &'static str {
        "dblp"
    }

    fn rank(&self) -> i32 {
        5
    }

    async fn lookup(
        &self,
        client: &Client,
        query: &LookupQuery,
    ) -> Result<Option<CanonicalMetadata>, EnrichError> {
        let search_term = if let Some(ref title) = query.title {
            title.trim()
        } else if let Some(ref doi) = query.doi {
            doi.trim()
        } else {
            return Ok(None);
        };

        if search_term.is_empty() {
            return Ok(None);
        }

        if !self.circuit_breaker.allow() {
            return Ok(None);
        }

        self.rate_limiter.acquire().await;

        let encoded: String =
            url::form_urlencoded::byte_serialize(search_term.as_bytes()).collect();
        let url = format!(
            "https://dblp.org/search/publ/api?q={}&format=json&h=1",
            encoded
        );

        let resp = client.get(&url).send().await;

        match resp {
            Ok(r) => {
                if r.status() == 429 {
                    self.circuit_breaker.record_429();
                    return Err(EnrichError::RateLimited { provider: "dblp" });
                }
                if !r.status().is_success() {
                    return Ok(None);
                }
                self.circuit_breaker.record_success();

                let body = r.text().await.map_err(EnrichError::Http)?;

                #[derive(Deserialize)]
                struct DblpSearchResults {
                    result: Option<DblpResultData>,
                }
                #[derive(Deserialize)]
                struct DblpResultData {
                    hits: Option<DblpHitsData>,
                }
                #[derive(Deserialize)]
                struct DblpHitsData {
                    hit: Option<Vec<DblpHitWrapper>>,
                }
                #[derive(Deserialize)]
                struct DblpHitWrapper {
                    info: Option<DblpHitDTO>,
                }

                if let Ok(search) = serde_json::from_str::<DblpSearchResults>(&body) {
                    if let Some(first) = search
                        .result
                        .and_then(|r| r.hits)
                        .and_then(|h| h.hit)
                        .and_then(|hits| hits.into_iter().next())
                        .and_then(|h| h.info)
                    {
                        return Ok(parse_dblp_dto(&first));
                    }
                }

                if let Ok(dto) = serde_json::from_str::<DblpHitDTO>(&body) {
                    return Ok(parse_dblp_dto(&dto));
                }

                Ok(None)
            }
            Err(e) => Err(EnrichError::Http(e)),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DblpHitDTO {
    pub title: Option<String>,
    pub authors: Option<DblpAuthorsField>,
    pub year: Option<serde_json::Value>,
    pub venue: Option<String>,
    #[serde(rename = "type")]
    pub hit_type: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub pages: Option<String>,
    pub publisher: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum DblpAuthorsField {
    Container { author: Option<DblpAuthorEntries> },
    List(Vec<String>),
    Single(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum DblpAuthorEntries {
    List(Vec<DblpAuthorText>),
    Single(DblpAuthorText),
    StringList(Vec<String>),
    SingleString(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct DblpAuthorText {
    pub text: Option<String>,
}

pub fn parse_dblp_dto(dto: &DblpHitDTO) -> Option<CanonicalMetadata> {
    let raw_title = dto.title.as_deref().unwrap_or("").trim();
    let title = raw_title.trim_end_matches('.').trim().to_string();
    if title.is_empty() {
        return None;
    }

    let mut meta = nib_codec::empty_canonical_metadata();
    meta.title = title;

    if let Some(ref authors_field) = dto.authors {
        match authors_field {
            DblpAuthorsField::Container { author } => {
                if let Some(entries) = author {
                    match entries {
                        DblpAuthorEntries::List(list) => {
                            for a in list {
                                if let Some(ref name) = a.text {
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
                        DblpAuthorEntries::Single(a) => {
                            if let Some(ref name) = a.text {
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
                        DblpAuthorEntries::StringList(list) => {
                            for name in list {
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
                        DblpAuthorEntries::SingleString(name) => {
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
            }
            DblpAuthorsField::List(list) => {
                for name in list {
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
            DblpAuthorsField::Single(name) => {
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

    if let Some(ref y_val) = dto.year {
        match y_val {
            serde_json::Value::Number(n) => {
                if let Some(y) = n.as_i64() {
                    meta.year = Some(y as i32);
                }
            }
            serde_json::Value::String(s) => {
                if let Ok(y) = s.trim().parse::<i32>() {
                    meta.year = Some(y);
                }
            }
            _ => {}
        }
    }

    meta.journal = dto.venue.clone();
    meta.publisher = dto.publisher.clone();
    meta.pages = dto.pages.clone();
    if let Some(ref p) = dto.pages {
        meta.number_of_pages = page_count_from_range(p);
    }

    if let Some(ref st) = dto.hit_type {
        meta.source_type_raw = Some(st.clone());
        let canonical = normalize_source_type(st);
        meta.source_type = Some(canonical.to_string());
    }

    if let Some(ref d) = dto.doi {
        let clean = normalize_doi(d);
        if !clean.is_empty() {
            meta.doi = Some(clean);
        }
    }

    if let Some(ref i) = dto.isbn {
        let clean = normalize_isbn(i);
        if !clean.is_empty() {
            meta.isbn = Some(clean);
        }
    }

    sync_identifiers(&mut meta);

    meta.provenance.insert(
        "source_type".to_string(),
        FieldProvenance {
            source: "dblp".to_string(),
            field: "type".to_string(),
        },
    );

    Some(meta)
}
