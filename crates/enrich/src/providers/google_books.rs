use std::sync::Arc;

use async_trait::async_trait;
use nib_etl::metadata::{CanonicalMetadata, Creator, CreatorRole, FieldProvenance};
use reqwest::Client;
use serde::Deserialize;

use super::{AcademicProvider, LookupQuery};
use crate::error::EnrichError;
use crate::normalize::{normalize_isbn, normalize_language, sync_identifiers};
use crate::rate_limiter::{CircuitBreaker, TokenBucket};

pub struct GoogleBooksProvider {
    rate_limiter: Arc<TokenBucket>,
    circuit_breaker: Arc<CircuitBreaker>,
    api_key: Option<String>,
}

impl GoogleBooksProvider {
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
impl AcademicProvider for GoogleBooksProvider {
    fn name(&self) -> &'static str {
        "google_books"
    }

    fn rank(&self) -> i32 {
        6
    }

    async fn lookup(
        &self,
        client: &Client,
        query: &LookupQuery,
    ) -> Result<Option<CanonicalMetadata>, EnrichError> {
        let isbn = match query.isbn {
            Some(ref i) if !i.trim().is_empty() => normalize_isbn(i),
            _ => {
                if let Some(ref title) = query.title {
                    let t = title.trim();
                    if !t.is_empty() {
                        let encoded: String =
                            url::form_urlencoded::byte_serialize(t.as_bytes()).collect();
                        let mut url = format!(
                            "https://www.googleapis.com/books/v1/volumes?q=intitle:{}&maxResults=1",
                            encoded
                        );
                        if let Some(ref k) = self.api_key {
                            url.push_str("&key=");
                            url.push_str(k);
                        }

                        if !self.circuit_breaker.allow() {
                            return Ok(None);
                        }
                        self.rate_limiter.acquire().await;

                        let resp = client.get(&url).send().await;
                        match resp {
                            Ok(r) => {
                                if r.status() == 429 {
                                    self.circuit_breaker.record_429();
                                    return Err(EnrichError::RateLimited {
                                        provider: "google_books",
                                    });
                                }
                                if !r.status().is_success() {
                                    return Ok(None);
                                }
                                self.circuit_breaker.record_success();

                                let body = r.text().await.map_err(EnrichError::Http)?;
                                #[derive(Deserialize)]
                                struct GoogleBooksSearch {
                                    items: Option<Vec<GoogleBooksVolumeWrapper>>,
                                }
                                #[derive(Deserialize)]
                                struct GoogleBooksVolumeWrapper {
                                    #[serde(rename = "volumeInfo")]
                                    volume_info: Option<GoogleBooksVolumeInfoDTO>,
                                }

                                if let Ok(search) = serde_json::from_str::<GoogleBooksSearch>(&body)
                                {
                                    if let Some(first) = search
                                        .items
                                        .and_then(|items| items.into_iter().next())
                                        .and_then(|w| w.volume_info)
                                    {
                                        return Ok(parse_google_books_dto(&first));
                                    }
                                }
                                return Ok(None);
                            }
                            Err(e) => return Err(EnrichError::Http(e)),
                        }
                    }
                }
                return Ok(None);
            }
        };

        if !self.circuit_breaker.allow() {
            return Ok(None);
        }

        self.rate_limiter.acquire().await;

        let encoded: String = url::form_urlencoded::byte_serialize(isbn.as_bytes()).collect();
        let mut url = format!(
            "https://www.googleapis.com/books/v1/volumes?q=isbn:{}",
            encoded
        );
        if let Some(ref k) = self.api_key {
            url.push_str("&key=");
            url.push_str(k);
        }

        let resp = client.get(&url).send().await;

        match resp {
            Ok(r) => {
                if r.status() == 429 {
                    self.circuit_breaker.record_429();
                    return Err(EnrichError::RateLimited {
                        provider: "google_books",
                    });
                }
                if !r.status().is_success() {
                    return Ok(None);
                }
                self.circuit_breaker.record_success();

                let body = r.text().await.map_err(EnrichError::Http)?;

                #[derive(Deserialize)]
                struct GoogleBooksSearch {
                    items: Option<Vec<GoogleBooksVolumeWrapper>>,
                }
                #[derive(Deserialize)]
                struct GoogleBooksVolumeWrapper {
                    #[serde(rename = "volumeInfo")]
                    volume_info: Option<GoogleBooksVolumeInfoDTO>,
                }

                if let Ok(search) = serde_json::from_str::<GoogleBooksSearch>(&body) {
                    if let Some(first) = search
                        .items
                        .and_then(|items| items.into_iter().next())
                        .and_then(|w| w.volume_info)
                    {
                        return Ok(parse_google_books_dto(&first));
                    }
                }

                if let Ok(dto) = serde_json::from_str::<GoogleBooksVolumeInfoDTO>(&body) {
                    return Ok(parse_google_books_dto(&dto));
                }

                Ok(None)
            }
            Err(e) => Err(EnrichError::Http(e)),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoogleBooksVolumeInfoDTO {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    pub publisher: Option<String>,
    #[serde(rename = "publishedDate")]
    pub published_date: Option<String>,
    #[serde(rename = "pageCount")]
    pub page_count: Option<i32>,
    pub language: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    pub description: Option<String>,
    #[serde(rename = "industryIdentifiers", default)]
    pub industry_identifiers: Vec<GoogleBooksIndustryIdentifier>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoogleBooksIndustryIdentifier {
    #[serde(rename = "type")]
    pub id_type: Option<String>,
    pub identifier: Option<String>,
}

pub fn parse_google_books_dto(dto: &GoogleBooksVolumeInfoDTO) -> Option<CanonicalMetadata> {
    let raw_title = dto.title.as_deref().unwrap_or("").trim();
    if raw_title.is_empty() {
        return None;
    }

    let title = if let Some(ref sub) = dto.subtitle {
        let sub_trimmed = sub.trim();
        if !sub_trimmed.is_empty() {
            format!("{}: {}", raw_title, sub_trimmed)
        } else {
            raw_title.to_string()
        }
    } else {
        raw_title.to_string()
    };

    let mut meta = nib_codec::empty_canonical_metadata();
    meta.title = title;
    meta.source_type = Some("book".to_string());
    meta.source_type_raw = Some("book".to_string());
    meta.publisher = dto.publisher.clone();
    meta.date = dto.published_date.clone();
    meta.number_of_pages = dto.page_count;
    meta.language = dto.language.as_deref().and_then(normalize_language);
    meta.abstract_text = dto.description.clone();

    if let Some(ref date_str) = dto.published_date {
        let re = regex::Regex::new(r"\b(\d{4})\b").unwrap();
        if let Some(caps) = re.captures(date_str) {
            if let Ok(y) = caps[1].parse::<i32>() {
                meta.year = Some(y);
            }
        }
    }

    for a in &dto.authors {
        let trimmed = a.trim();
        if !trimmed.is_empty() {
            meta.authors.push(trimmed.to_string());
            meta.creators.push(Creator {
                name: trimmed.to_string(),
                role: CreatorRole::Author,
            });
        }
    }

    for c in &dto.categories {
        let trimmed = c.trim();
        if !trimmed.is_empty() {
            meta.topics.push(trimmed.to_string());
        }
    }

    // Extract ISBN (prefer ISBN_13, then ISBN_10)
    let mut isbn_13 = None;
    let mut isbn_10 = None;
    for id in &dto.industry_identifiers {
        if let (Some(ref t), Some(ref val)) = (&id.id_type, &id.identifier) {
            let clean = normalize_isbn(val);
            if !clean.is_empty() {
                if t.eq_ignore_ascii_case("ISBN_13") {
                    isbn_13 = Some(clean);
                } else if t.eq_ignore_ascii_case("ISBN_10") {
                    isbn_10 = Some(clean);
                }
            }
        }
    }
    meta.isbn = isbn_13.or(isbn_10);

    sync_identifiers(&mut meta);

    meta.provenance.insert(
        "source_type".to_string(),
        FieldProvenance {
            source: "google_books".to_string(),
            field: "type".to_string(),
        },
    );
    if meta.isbn.is_some() {
        meta.provenance.insert(
            "isbn".to_string(),
            FieldProvenance {
                source: "google_books".to_string(),
                field: "industryIdentifiers".to_string(),
            },
        );
    }

    Some(meta)
}
