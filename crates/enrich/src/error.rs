use thiserror::Error;

#[derive(Debug, Error)]
pub enum EnrichError {
    #[error("provider {provider} request failed: {message}")]
    RequestFailed {
        provider: &'static str,
        message: String,
    },

    #[error("provider {provider} rate limit exceeded")]
    RateLimited { provider: &'static str },

    #[error("circuit breaker tripped for provider {provider}")]
    CircuitTripped { provider: &'static str },

    #[error("json parsing error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("xml parsing error: {0}")]
    Xml(String),

    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("record not found")]
    NotFound,

    #[error("context canceled")]
    Canceled,

    #[error("unsupported enrichment provider: {0}")]
    UnsupportedProvider(String),

    #[error("invalid query: {0}")]
    InvalidQuery(String),
}
