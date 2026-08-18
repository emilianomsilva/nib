use std::collections::HashSet;
use std::env;
use std::path::PathBuf;

use crate::error::AppError;

pub const DEFAULT_MAX_REQUEST_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB
pub const DEFAULT_HTTP_PORT: u16 = 8095;
pub const DEFAULT_SEARCH_CANDIDATE_LIMIT: usize = 300;

/// Central configuration for all Toth services.
#[derive(Debug, Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub database_path: PathBuf,
    pub index_database_path: PathBuf,
    pub attachment_dir: PathBuf,
    pub lock_path: PathBuf,
    pub etl_addr: String,
    pub provider_cache_path: PathBuf,
    pub openalex_email: String,
    pub openalex_api_key: String,
    pub semantic_scholar_key: String,
    pub pubmed_api_key: String,
    pub google_books_key: String,
    pub crossref_plus_token: String,
    pub http_host: String,
    pub cors_origins: Vec<String>,
    pub http_port: u16,
    pub log_format: String,
    pub max_request_bytes: u64,
    pub search_candidate_limit: usize,
}

fn default_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .map(|p| p.join("toth"))
        .unwrap_or_else(|| PathBuf::from("./data"))
}

impl Default for Config {
    fn default() -> Self {
        let data_dir = default_data_dir();
        Self {
            database_path: data_dir.join("toth.db"),
            index_database_path: data_dir.join("toth.index.db"),
            attachment_dir: data_dir.join("attachments"),
            lock_path: data_dir.join("toth.lock"),
            etl_addr: "http://127.0.0.1:50051".to_string(),
            provider_cache_path: data_dir.join("cache"),
            openalex_email: String::new(),
            openalex_api_key: String::new(),
            semantic_scholar_key: String::new(),
            pubmed_api_key: String::new(),
            google_books_key: String::new(),
            crossref_plus_token: String::new(),
            http_host: "127.0.0.1".to_string(),
            cors_origins: Vec::new(),
            http_port: DEFAULT_HTTP_PORT,
            log_format: "text".to_string(),
            max_request_bytes: DEFAULT_MAX_REQUEST_BYTES,
            search_candidate_limit: DEFAULT_SEARCH_CANDIDATE_LIMIT,
            data_dir,
        }
    }
}

impl Config {
    /// Load configuration with environment variable overrides.
    pub fn load_from_env() -> Result<Self, AppError> {
        let data_dir = env::var("TOTH_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| default_data_dir());

        let database_path = env::var("TOTH_DB_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("toth.db"));

        let index_database_path = env::var("TOTH_INDEX_DB_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("toth.index.db"));

        let attachment_dir = env::var("TOTH_ATTACHMENT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("attachments"));

        let lock_path = env::var("TOTH_LOCK_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("toth.lock"));

        let etl_addr =
            env::var("TOTH_ETL_ADDR").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());

        let provider_cache_path = env::var("TOTH_PROVIDER_CACHE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| data_dir.join("cache"));

        let openalex_email = env::var("TOTH_OPENALEX_EMAIL")
            .unwrap_or_default()
            .trim()
            .to_string();
        let openalex_api_key = env::var("TOTH_OPENALEX_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();
        let semantic_scholar_key = env::var("TOTH_SEMANTIC_SCHOLAR_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();
        let pubmed_api_key = env::var("TOTH_PUBMED_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();
        let google_books_key = env::var("TOTH_GOOGLE_BOOKS_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();
        let crossref_plus_token = env::var("TOTH_CROSSREF_PLUS_TOKEN")
            .unwrap_or_default()
            .trim()
            .to_string();

        let http_host = env::var("TOTH_HTTP_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        if http_host.trim().is_empty() {
            return Err(AppError::InvalidInput("empty TOTH_HTTP_HOST".to_string()));
        }

        let cors_origins = env::var("TOTH_CORS_ORIGINS")
            .map(|s| split_csv(&s))
            .unwrap_or_default();

        let log_format = env::var("TOTH_LOG_FORMAT").unwrap_or_else(|_| "text".to_string());

        let http_port = if let Ok(port_str) = env::var("TOTH_HTTP_PORT") {
            port_str.parse::<u16>().map_err(|_| {
                AppError::InvalidInput(format!("invalid TOTH_HTTP_PORT: {port_str}"))
            })?
        } else {
            DEFAULT_HTTP_PORT
        };

        let max_request_bytes = if let Ok(max_str) = env::var("TOTH_MAX_REQUEST_BYTES") {
            let val = max_str.parse::<u64>().map_err(|_| {
                AppError::InvalidInput(format!("invalid TOTH_MAX_REQUEST_BYTES: {max_str}"))
            })?;
            if val == 0 || val > DEFAULT_MAX_REQUEST_BYTES {
                return Err(AppError::InvalidInput(format!(
                    "TOTH_MAX_REQUEST_BYTES must be between 1 and {DEFAULT_MAX_REQUEST_BYTES}"
                )));
            }
            val
        } else {
            DEFAULT_MAX_REQUEST_BYTES
        };

        let search_candidate_limit = if let Ok(cand_str) = env::var("TOTH_SEARCH_CANDIDATE_LIMIT") {
            let n = cand_str.parse::<usize>().map_err(|_| {
                AppError::InvalidInput(format!("invalid TOTH_SEARCH_CANDIDATE_LIMIT: {cand_str}"))
            })?;
            if !(50..=5000).contains(&n) {
                return Err(AppError::InvalidInput(
                    "TOTH_SEARCH_CANDIDATE_LIMIT must be between 50 and 5000".to_string(),
                ));
            }
            n
        } else {
            DEFAULT_SEARCH_CANDIDATE_LIMIT
        };

        Ok(Self {
            data_dir,
            database_path,
            index_database_path,
            attachment_dir,
            lock_path,
            etl_addr,
            provider_cache_path,
            openalex_email,
            openalex_api_key,
            semantic_scholar_key,
            pubmed_api_key,
            google_books_key,
            crossref_plus_token,
            http_host,
            cors_origins,
            http_port,
            log_format,
            max_request_bytes,
            search_candidate_limit,
        })
    }

    /// Construct enrichment configuration for `toth_enrich::EnrichmentEngine`.
    pub fn to_enrichment_config(&self) -> toth_enrich::EnrichmentConfig {
        toth_enrich::EnrichmentConfig {
            mailto: if self.openalex_email.is_empty() {
                None
            } else {
                Some(self.openalex_email.clone())
            },
            openalex_api_key: if self.openalex_api_key.is_empty() {
                None
            } else {
                Some(self.openalex_api_key.clone())
            },
            crossref_plus_token: if self.crossref_plus_token.is_empty() {
                None
            } else {
                Some(self.crossref_plus_token.clone())
            },
            pubmed_api_key: if self.pubmed_api_key.is_empty() {
                None
            } else {
                Some(self.pubmed_api_key.clone())
            },
            semantic_scholar_key: if self.semantic_scholar_key.is_empty() {
                None
            } else {
                Some(self.semantic_scholar_key.clone())
            },
            google_books_key: if self.google_books_key.is_empty() {
                None
            } else {
                Some(self.google_books_key.clone())
            },
            cache_dir: Some(self.provider_cache_path.clone()),
            ..Default::default()
        }
    }

    /// Ensure required data directories exist.
    pub fn ensure_directories(&self) -> Result<(), AppError> {
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.attachment_dir)?;
        std::fs::create_dir_all(&self.provider_cache_path)?;
        if let Some(parent) = self.database_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if let Some(parent) = self.index_database_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    /// Helper for in-memory or test configuration.
    pub fn in_memory() -> Self {
        Self {
            database_path: PathBuf::from(":memory:"),
            index_database_path: PathBuf::from(":memory:"),
            ..Default::default()
        }
    }
}

fn split_csv(input: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for part in input.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}
