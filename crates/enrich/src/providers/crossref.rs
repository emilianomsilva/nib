use std::sync::Arc;

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;
use toth_etl::metadata::CanonicalMetadata;

use super::{dto, AcademicProvider, LookupQuery};
use crate::error::EnrichError;
use crate::rate_limiter::{CircuitBreaker, TokenBucket};

pub struct CrossRefProvider {
    rate_limiter: Arc<TokenBucket>,
    circuit_breaker: Arc<CircuitBreaker>,
    plus_token: Option<String>,
    user_agent: String,
}

impl CrossRefProvider {
    pub fn new(
        rate_limiter: Arc<TokenBucket>,
        circuit_breaker: Arc<CircuitBreaker>,
        plus_token: Option<String>,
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
            plus_token,
            user_agent: ua,
        }
    }
}

#[async_trait]
impl AcademicProvider for CrossRefProvider {
    fn name(&self) -> &'static str {
        "crossref"
    }

    fn rank(&self) -> i32 {
        2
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

        let url = if let Some(ref doi) = query.doi {
            let encoded: String = url::form_urlencoded::byte_serialize(doi.as_bytes()).collect();
            format!("https://api.crossref.org/works/{}", encoded)
        } else if let Some(ref title) = query.title {
            let encoded: String = url::form_urlencoded::byte_serialize(title.as_bytes()).collect();
            format!(
                "https://api.crossref.org/works?query.title={}&rows=1",
                encoded
            )
        } else {
            return Ok(None);
        };

        let mut req = client.get(&url).header("User-Agent", &self.user_agent);
        if let Some(ref token) = self.plus_token {
            req = req.header("Crossref-Plus-API-Token", format!("Bearer {}", token));
        }

        let resp = req.send().await;

        match resp {
            Ok(r) => {
                if r.status() == 429 {
                    self.circuit_breaker.record_429();
                    return Err(EnrichError::RateLimited {
                        provider: "crossref",
                    });
                }
                if !r.status().is_success() {
                    return Ok(None);
                }
                self.circuit_breaker.record_success();

                let body = r.text().await.map_err(EnrichError::Http)?;
                if query.doi.is_some() {
                    let res: dto::CrossRefResponse = serde_json::from_str(&body)?;
                    if let Some(msg) = res.message {
                        return Ok(dto::parse_crossref_dto(&msg));
                    }
                } else {
                    #[derive(Deserialize)]
                    struct CrossRefSearchMsg {
                        items: Vec<dto::CrossRefWorkDTO>,
                    }
                    #[derive(Deserialize)]
                    struct CrossRefSearchResponse {
                        message: Option<CrossRefSearchMsg>,
                    }
                    if let Ok(res) = serde_json::from_str::<CrossRefSearchResponse>(&body) {
                        if let Some(msg) = res.message {
                            if let Some(first) = msg.items.first() {
                                return Ok(dto::parse_crossref_dto(first));
                            }
                        }
                    }
                }
                Ok(None)
            }
            Err(e) => Err(EnrichError::Http(e)),
        }
    }
}
