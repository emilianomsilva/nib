use std::sync::Arc;

use async_trait::async_trait;
use reqwest::Client;
use toth_etl::metadata::CanonicalMetadata;

use super::{dto, AcademicProvider, LookupQuery};
use crate::error::EnrichError;
use crate::normalize::normalize_isbn;
use crate::rate_limiter::{CircuitBreaker, TokenBucket};

pub struct OpenLibraryProvider {
    rate_limiter: Arc<TokenBucket>,
    circuit_breaker: Arc<CircuitBreaker>,
}

impl OpenLibraryProvider {
    pub fn new(rate_limiter: Arc<TokenBucket>, circuit_breaker: Arc<CircuitBreaker>) -> Self {
        Self {
            rate_limiter,
            circuit_breaker,
        }
    }
}

#[async_trait]
impl AcademicProvider for OpenLibraryProvider {
    fn name(&self) -> &'static str {
        "open_library"
    }

    fn rank(&self) -> i32 {
        7
    }

    async fn lookup(
        &self,
        client: &Client,
        query: &LookupQuery,
    ) -> Result<Option<CanonicalMetadata>, EnrichError> {
        let isbn = match query.isbn {
            Some(ref i) if !i.trim().is_empty() => normalize_isbn(i),
            _ => return Ok(None),
        };

        if !self.circuit_breaker.allow() {
            return Ok(None);
        }

        self.rate_limiter.acquire().await;

        let url = format!("https://openlibrary.org/isbn/{}.json", isbn);
        let resp = client.get(&url).send().await;

        match resp {
            Ok(r) => {
                if r.status() == 429 {
                    self.circuit_breaker.record_429();
                    return Err(EnrichError::RateLimited {
                        provider: "open_library",
                    });
                }
                if !r.status().is_success() {
                    return Ok(None);
                }
                self.circuit_breaker.record_success();

                let body = r.text().await.map_err(EnrichError::Http)?;
                let dto: dto::OpenLibraryBookDTO = serde_json::from_str(&body)?;
                Ok(dto::parse_open_library_dto(&dto))
            }
            Err(e) => Err(EnrichError::Http(e)),
        }
    }
}
