use std::sync::Arc;

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use toth_etl::metadata::CanonicalMetadata;

use super::{dto, AcademicProvider, LookupQuery};
use crate::error::EnrichError;
use crate::rate_limiter::{CircuitBreaker, TokenBucket};

pub struct OpenAlexProvider {
    rate_limiter: Arc<TokenBucket>,
    circuit_breaker: Arc<CircuitBreaker>,
    api_key: Option<String>,
    user_agent: String,
}

impl OpenAlexProvider {
    pub fn new(
        rate_limiter: Arc<TokenBucket>,
        circuit_breaker: Arc<CircuitBreaker>,
        api_key: Option<String>,
        mailto: Option<&str>,
    ) -> Self {
        let ua = if let Some(m) = mailto {
            format!("Toth/0.1 (https://github.com/toth-rs/toth; mailto:{})", m)
        } else {
            "Toth/0.1 (https://github.com/toth-rs/toth)".to_string()
        };
        Self {
            rate_limiter,
            circuit_breaker,
            api_key,
            user_agent: ua,
        }
    }
}

#[async_trait]
impl AcademicProvider for OpenAlexProvider {
    fn name(&self) -> &'static str {
        "openalex"
    }

    fn rank(&self) -> i32 {
        1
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

        let mut url = if let Some(ref doi) = query.doi {
            let encoded: String = url::form_urlencoded::byte_serialize(doi.as_bytes()).collect();
            format!("https://api.openalex.org/works/doi:{}", encoded)
        } else if let Some(ref arxiv) = query.arxiv_id {
            let encoded: String = url::form_urlencoded::byte_serialize(arxiv.as_bytes()).collect();
            format!("https://api.openalex.org/works/arxiv:{}", encoded)
        } else if let Some(ref pmid) = query.pmid {
            let encoded: String = url::form_urlencoded::byte_serialize(pmid.as_bytes()).collect();
            format!("https://api.openalex.org/works/pmid:{}", encoded)
        } else if let Some(ref title) = query.title {
            let encoded: String = url::form_urlencoded::byte_serialize(title.as_bytes()).collect();
            format!(
                "https://api.openalex.org/works?search={}&per-page=1",
                encoded
            )
        } else {
            return Ok(None);
        };

        if let Some(ref key) = self.api_key {
            let sep = if url.contains('?') { "&" } else { "?" };
            url.push_str(&format!("{}api_key={}", sep, key));
        }

        let resp = client
            .get(&url)
            .header("User-Agent", &self.user_agent)
            .send()
            .await;

        match resp {
            Ok(r) => {
                if r.status() == 429 {
                    self.circuit_breaker.record_429();
                    return Err(EnrichError::RateLimited {
                        provider: "openalex",
                    });
                }
                if !r.status().is_success() {
                    return Ok(None);
                }
                self.circuit_breaker.record_success();

                let body = r.text().await.map_err(EnrichError::Http)?;
                if query.doi.is_some() || query.arxiv_id.is_some() || query.pmid.is_some() {
                    let dto: dto::OpenAlexWorkDTO = serde_json::from_str(&body)?;
                    Ok(dto::parse_openalex_dto(&dto))
                } else {
                    #[derive(Deserialize)]
                    struct OpenAlexResults {
                        results: Option<Vec<dto::OpenAlexWorkDTO>>,
                    }
                    if let Ok(res) = serde_json::from_str::<OpenAlexResults>(&body) {
                        if let Some(first) = res.results.and_then(|r| r.into_iter().next()) {
                            return Ok(dto::parse_openalex_dto(&first));
                        }
                    }
                    if let Ok(dto) = serde_json::from_str::<dto::OpenAlexWorkDTO>(&body) {
                        return Ok(dto::parse_openalex_dto(&dto));
                    }
                    Ok(None)
                }
            }
            Err(e) => Err(EnrichError::Http(e)),
        }
    }
}
