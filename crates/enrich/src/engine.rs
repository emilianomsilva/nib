use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::Client;
use serde::{Deserialize, Serialize};
use toth_etl::metadata::{CanonicalMetadata, FieldProvenance};

use crate::cache::DiskCache;
use crate::error::EnrichError;
use crate::merge::merge_canonical_metadata;
use crate::normalize::{clone_and_normalize, sync_identifiers};
use crate::providers::{
    AcademicProvider, CrossRefProvider, DblpProvider, GoogleBooksProvider, LookupQuery,
    OpenAlexProvider, OpenLibraryProvider, PubMedProvider, SemanticScholarProvider,
};
use crate::rate_limiter::{calculate_backoff, CircuitBreaker, TokenBucket};

/// ProviderTrace records trace info for each provider invoked.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTrace {
    pub provider: String,
    pub url: String,
    pub status: u16,
    pub cached: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub duration: Duration,
}

/// Outcome represents the result of an enrichment run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichOutcome {
    pub metadata: CanonicalMetadata,
    pub traces: Vec<ProviderTrace>,
    pub warnings: Vec<String>,
}

/// Configuration for the enrichment engine.
#[derive(Debug, Clone)]
pub struct EnrichmentConfig {
    pub cache_dir: Option<PathBuf>,
    pub mailto: Option<String>,
    pub openalex_api_key: Option<String>,
    pub crossref_plus_token: Option<String>,
    pub pubmed_api_key: Option<String>,
    pub semantic_scholar_key: Option<String>,
    pub google_books_key: Option<String>,
    pub requests_per_second_map: HashMap<String, f64>,
    pub openalex_enabled: bool,
    pub crossref_enabled: bool,
    pub pubmed_enabled: bool,
    pub semantic_scholar_enabled: bool,
    pub dblp_enabled: bool,
    pub google_books_enabled: bool,
    pub open_library_enabled: bool,
    pub timeout: Duration,
    pub http_client: Option<Client>,
}

impl Default for EnrichmentConfig {
    fn default() -> Self {
        Self {
            cache_dir: None,
            mailto: None,
            openalex_api_key: None,
            crossref_plus_token: None,
            pubmed_api_key: None,
            semantic_scholar_key: None,
            google_books_key: None,
            requests_per_second_map: HashMap::new(),
            openalex_enabled: true,
            crossref_enabled: true,
            pubmed_enabled: true,
            semantic_scholar_enabled: true,
            dblp_enabled: true,
            google_books_enabled: true,
            open_library_enabled: true,
            timeout: Duration::from_secs(30),
            http_client: None,
        }
    }
}

pub struct EnrichmentEngine {
    client: Client,
    cache: Arc<DiskCache>,
    config: EnrichmentConfig,
    rate_limiters: HashMap<String, Arc<TokenBucket>>,
    circuit_breakers: HashMap<String, Arc<CircuitBreaker>>,
    providers: HashMap<String, Arc<dyn AcademicProvider>>,
}

impl EnrichmentEngine {
    pub fn new(config: EnrichmentConfig) -> Self {
        let client = if let Some(ref c) = config.http_client {
            c.clone()
        } else {
            Client::builder()
                .timeout(config.timeout)
                .build()
                .unwrap_or_else(|_| Client::new())
        };

        let cache = Arc::new(DiskCache::new(config.cache_dir.clone()));

        let mut rate_limiters = HashMap::new();
        let mut circuit_breakers = HashMap::new();

        let default_limits = [
            ("openalex", 10.0),
            ("crossref", 10.0),
            ("pubmed", 3.0),
            ("semantic_scholar", 5.0),
            ("dblp", 5.0),
            ("google_books", 10.0),
            ("open_library", 5.0),
        ];

        for (name, default_rps) in default_limits {
            let rps = config
                .requests_per_second_map
                .get(name)
                .copied()
                .unwrap_or(default_rps);
            rate_limiters.insert(name.to_string(), Arc::new(TokenBucket::new(rps)));
            circuit_breakers.insert(
                name.to_string(),
                Arc::new(CircuitBreaker::new(3, Duration::from_secs(60))),
            );
        }

        let mut providers: HashMap<String, Arc<dyn AcademicProvider>> = HashMap::new();

        if config.openalex_enabled {
            let rl = Arc::clone(&rate_limiters["openalex"]);
            let cb = Arc::clone(&circuit_breakers["openalex"]);
            providers.insert(
                "openalex".to_string(),
                Arc::new(OpenAlexProvider::new(
                    rl,
                    cb,
                    config.openalex_api_key.clone(),
                    config.mailto.as_deref(),
                )),
            );
        }

        if config.crossref_enabled {
            let rl = Arc::clone(&rate_limiters["crossref"]);
            let cb = Arc::clone(&circuit_breakers["crossref"]);
            providers.insert(
                "crossref".to_string(),
                Arc::new(CrossRefProvider::new(
                    rl,
                    cb,
                    config.crossref_plus_token.clone(),
                    config.mailto.as_deref(),
                )),
            );
        }

        if config.pubmed_enabled {
            let rl = Arc::clone(&rate_limiters["pubmed"]);
            let cb = Arc::clone(&circuit_breakers["pubmed"]);
            providers.insert(
                "pubmed".to_string(),
                Arc::new(PubMedProvider::new(
                    rl,
                    cb,
                    config.pubmed_api_key.clone(),
                    config.mailto.as_deref(),
                )),
            );
        }

        if config.semantic_scholar_enabled {
            let rl = Arc::clone(&rate_limiters["semantic_scholar"]);
            let cb = Arc::clone(&circuit_breakers["semantic_scholar"]);
            providers.insert(
                "semantic_scholar".to_string(),
                Arc::new(SemanticScholarProvider::new(
                    rl,
                    cb,
                    config.semantic_scholar_key.clone(),
                )),
            );
        }

        if config.dblp_enabled {
            let rl = Arc::clone(&rate_limiters["dblp"]);
            let cb = Arc::clone(&circuit_breakers["dblp"]);
            providers.insert("dblp".to_string(), Arc::new(DblpProvider::new(rl, cb)));
        }

        if config.google_books_enabled {
            let rl = Arc::clone(&rate_limiters["google_books"]);
            let cb = Arc::clone(&circuit_breakers["google_books"]);
            providers.insert(
                "google_books".to_string(),
                Arc::new(GoogleBooksProvider::new(
                    rl,
                    cb,
                    config.google_books_key.clone(),
                )),
            );
        }

        if config.open_library_enabled {
            let rl = Arc::clone(&rate_limiters["open_library"]);
            let cb = Arc::clone(&circuit_breakers["open_library"]);
            providers.insert(
                "open_library".to_string(),
                Arc::new(OpenLibraryProvider::new(rl, cb)),
            );
        }

        Self {
            client,
            cache,
            config,
            rate_limiters,
            circuit_breakers,
            providers,
        }
    }

    pub fn cache(&self) -> &Arc<DiskCache> {
        &self.cache
    }

    /// Execute a GET request with caching, rate limiting, 429 retry, credential redaction, and circuit breaker.
    pub async fn execute_get(
        &self,
        provider_name: &str,
        raw_url: &str,
    ) -> (Result<String, EnrichError>, ProviderTrace) {
        let start = Instant::now();
        let trace_url = redact_trace_url(raw_url);

        // Check cache
        if let Some(cached) = self.cache.get(raw_url) {
            let trace = ProviderTrace {
                provider: provider_name.to_string(),
                url: trace_url,
                status: cached.status,
                cached: true,
                error: if cached.status != 200 {
                    Some(format!("HTTP {} (cached negative response)", cached.status))
                } else {
                    None
                },
                duration: start.elapsed(),
            };
            if cached.status != 200 {
                return (Err(EnrichError::NotFound), trace);
            }
            return (Ok(cached.body), trace);
        }

        // Circuit breaker check
        if let Some(cb) = self.circuit_breakers.get(provider_name) {
            if !cb.allow() {
                let err_msg = format!("circuit breaker tripped for provider {}", provider_name);
                let trace = ProviderTrace {
                    provider: provider_name.to_string(),
                    url: trace_url,
                    status: 429,
                    cached: false,
                    error: Some(err_msg),
                    duration: start.elapsed(),
                };
                let static_name: &'static str =
                    Box::leak(provider_name.to_string().into_boxed_str());
                return (
                    Err(EnrichError::CircuitTripped {
                        provider: static_name,
                    }),
                    trace,
                );
            }
        }

        // Rate limiter acquire
        if let Some(rl) = self.rate_limiters.get(provider_name) {
            rl.acquire().await;
        }

        let user_email = self.config.mailto.as_deref().unwrap_or("user@example.com");
        let user_agent = format!("toth/0.1 (mailto:{})", user_email);

        let max_retries = 2;
        let mut last_status = 0;
        let mut last_error: Option<String> = None;
        let mut body_res: Option<String> = None;

        for attempt in 0..=max_retries {
            let mut req = self.client.get(raw_url).header("User-Agent", &user_agent);

            if provider_name == "crossref" {
                if let Some(ref tok) = self.config.crossref_plus_token {
                    req = req.header("Crossref-Plus-API-Token", format!("Bearer {}", tok));
                }
            } else if provider_name == "semantic_scholar" {
                if let Some(ref key) = self.config.semantic_scholar_key {
                    req = req.header("x-api-key", key);
                }
            }

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    last_status = status;

                    if status == 429 {
                        if let Some(cb) = self.circuit_breakers.get(provider_name) {
                            cb.record_429();
                        }
                        if attempt < max_retries {
                            let retry_after = resp
                                .headers()
                                .get("Retry-After")
                                .and_then(|h| h.to_str().ok());
                            let backoff = calculate_backoff(attempt, retry_after);
                            tokio::time::sleep(backoff).await;
                            continue;
                        } else {
                            last_error = Some("HTTP 429 (rate limited)".to_string());
                            break;
                        }
                    }

                    if status == 404 {
                        self.cache.put(raw_url, "", 404);
                        if let Some(cb) = self.circuit_breakers.get(provider_name) {
                            cb.record_success();
                        }
                        last_error = Some("HTTP 404 (not found)".to_string());
                        break;
                    }

                    if !resp.status().is_success() {
                        last_error = Some(format!("HTTP {}", status));
                        break;
                    }

                    // Success
                    if let Ok(text) = resp.text().await {
                        self.cache.put(raw_url, &text, 200);
                        if let Some(cb) = self.circuit_breakers.get(provider_name) {
                            cb.record_success();
                        }
                        body_res = Some(text);
                    } else {
                        last_error = Some("Failed to read response body".to_string());
                    }
                    break;
                }
                Err(e) => {
                    last_error = Some(e.to_string());
                    break;
                }
            }
        }

        let duration = start.elapsed();
        let trace = ProviderTrace {
            provider: provider_name.to_string(),
            url: trace_url,
            status: last_status,
            cached: false,
            error: last_error.clone(),
            duration,
        };

        if let Some(body) = body_res {
            (Ok(body), trace)
        } else if last_status == 404 {
            (Err(EnrichError::NotFound), trace)
        } else if last_status == 429 {
            let static_name: &'static str = Box::leak(provider_name.to_string().into_boxed_str());
            (
                Err(EnrichError::RateLimited {
                    provider: static_name,
                }),
                trace,
            )
        } else {
            let msg = last_error.unwrap_or_else(|| format!("HTTP {}", last_status));
            let static_name: &'static str = Box::leak(provider_name.to_string().into_boxed_str());
            (
                Err(EnrichError::RequestFailed {
                    provider: static_name,
                    message: msg,
                }),
                trace,
            )
        }
    }

    /// Queries exactly one provider and returns that provider's raw canonical candidate without mutating seed.
    pub async fn lookup_provider(
        &self,
        provider: &str,
        seed: &CanonicalMetadata,
    ) -> Result<Option<CanonicalMetadata>, EnrichError> {
        let (meta, _) = self.lookup_provider_with_trace(provider, seed).await?;
        Ok(meta)
    }

    /// Queries exactly one provider, returning the candidate and trace.
    pub async fn lookup_provider_with_trace(
        &self,
        provider: &str,
        seed: &CanonicalMetadata,
    ) -> Result<(Option<CanonicalMetadata>, Vec<ProviderTrace>), EnrichError> {
        let p_name = provider.trim().to_lowercase();
        let provider_obj = self
            .providers
            .get(&p_name)
            .ok_or_else(|| EnrichError::UnsupportedProvider(provider.to_string()))?;

        let base = clone_and_normalize(seed);
        let query = LookupQuery {
            doi: base.doi.clone(),
            isbn: base.isbn.clone(),
            issn: base.issn.clone(),
            pmid: base.pmid.clone(),
            pmcid: base.pmcid.clone(),
            arxiv_id: base.arxiv_id.clone(),
            title: if base.title.trim().is_empty() {
                None
            } else {
                Some(base.title.trim().to_string())
            },
            authors: base.authors.clone(),
        };

        let start = Instant::now();
        let res = provider_obj.lookup(&self.client, &query).await;
        let duration = start.elapsed();

        match res {
            Ok(Some(mut meta)) => {
                // If OpenAlex used title search, verify plausible title match
                if p_name == "openalex"
                    && base.doi.is_none()
                    && base.arxiv_id.is_none()
                    && base.pmid.is_none()
                    && !plausible_title_match(&base, &meta)
                {
                    let trace = ProviderTrace {
                        provider: p_name,
                        url: format!("https://api.openalex.org/works?search={}", base.title),
                        status: 200,
                        cached: false,
                        error: Some("low-confidence candidate".to_string()),
                        duration,
                    };
                    return Ok((None, vec![trace]));
                }

                stamp_provider_provenance(&mut meta, &p_name);
                sync_identifiers(&mut meta);

                let trace = ProviderTrace {
                    provider: p_name,
                    url: format!(
                        "{}:{}",
                        provider_obj.name(),
                        base.doi.as_deref().unwrap_or(&base.title)
                    ),
                    status: 200,
                    cached: false,
                    error: None,
                    duration,
                };

                Ok((Some(meta), vec![trace]))
            }
            Ok(None) => {
                let trace = ProviderTrace {
                    provider: p_name,
                    url: format!(
                        "{}:{}",
                        provider_obj.name(),
                        base.doi.as_deref().unwrap_or(&base.title)
                    ),
                    status: 404,
                    cached: false,
                    error: Some("not found".to_string()),
                    duration,
                };
                Ok((None, vec![trace]))
            }
            Err(e) => {
                let _trace = ProviderTrace {
                    provider: p_name,
                    url: format!(
                        "{}:{}",
                        provider_obj.name(),
                        base.doi.as_deref().unwrap_or(&base.title)
                    ),
                    status: match &e {
                        EnrichError::RateLimited { .. } | EnrichError::CircuitTripped { .. } => 429,
                        EnrichError::NotFound => 404,
                        _ => 500,
                    },
                    cached: false,
                    error: Some(e.to_string()),
                    duration,
                };
                Err(e)
            }
        }
    }

    async fn try_lookup_and_merge(
        &self,
        provider: &str,
        current: &mut CanonicalMetadata,
        traces: &mut Vec<ProviderTrace>,
        warnings: &mut Vec<String>,
    ) -> bool {
        if !self.providers.contains_key(provider) {
            return false;
        }
        match self.lookup_provider_with_trace(provider, current).await {
            Ok((Some(candidate), prov_traces)) => {
                traces.extend(prov_traces);
                if let Some(merged) =
                    merge_canonical_metadata(Some(current), Some(&candidate), provider)
                {
                    *current = merged;
                    sync_identifiers(current);
                }
                true
            }
            Ok((None, prov_traces)) => {
                traces.extend(prov_traces);
                false
            }
            Err(e) => {
                warnings.push(format!("{} lookup unavailable: {}", provider, e));
                false
            }
        }
    }

    /// Enriches a document's metadata executing the deterministic cascade.
    pub async fn enrich(&self, seed: &CanonicalMetadata) -> Result<EnrichOutcome, EnrichError> {
        let mut current = clone_and_normalize(seed);
        let mut traces = Vec::new();
        let mut warnings = Vec::new();

        // 1. Canonical provider: OpenAlex
        let openalex_resolved = self
            .try_lookup_and_merge("openalex", &mut current, &mut traces, &mut warnings)
            .await;

        // 2. Unresolved core bibliographic data activates an identifier-appropriate fallback
        if !openalex_resolved || missing_core_metadata(&current) {
            if current.doi.as_ref().is_some_and(|d| !d.trim().is_empty())
                && self.providers.contains_key("crossref")
            {
                self.try_lookup_and_merge("crossref", &mut current, &mut traces, &mut warnings)
                    .await;
            } else if current.pmid.as_ref().is_some_and(|p| !p.trim().is_empty())
                && self.providers.contains_key("pubmed")
            {
                self.try_lookup_and_merge("pubmed", &mut current, &mut traces, &mut warnings)
                    .await;
            } else if current.isbn.as_ref().is_some_and(|i| !i.trim().is_empty()) {
                let gb_ok = self
                    .try_lookup_and_merge("google_books", &mut current, &mut traces, &mut warnings)
                    .await;
                if !gb_ok
                    && missing_core_metadata(&current)
                    && self.providers.contains_key("open_library")
                {
                    self.try_lookup_and_merge(
                        "open_library",
                        &mut current,
                        &mut traces,
                        &mut warnings,
                    )
                    .await;
                }
            } else if !current.title.trim().is_empty() && self.providers.contains_key("dblp") {
                self.try_lookup_and_merge("dblp", &mut current, &mut traces, &mut warnings)
                    .await;
            }
        }

        // 3. Missing abstracts are a separate field class
        if current
            .abstract_text
            .as_ref()
            .is_none_or(|a| a.trim().is_empty())
        {
            if current.pmid.as_ref().is_some_and(|p| !p.trim().is_empty())
                && !already_queried(&traces, "pubmed")
                && self.providers.contains_key("pubmed")
            {
                self.try_lookup_and_merge("pubmed", &mut current, &mut traces, &mut warnings)
                    .await;
            } else if current.doi.as_ref().is_some_and(|d| !d.trim().is_empty())
                && !already_queried(&traces, "semantic_scholar")
                && self.providers.contains_key("semantic_scholar")
            {
                self.try_lookup_and_merge(
                    "semantic_scholar",
                    &mut current,
                    &mut traces,
                    &mut warnings,
                )
                .await;
            }
        }

        // 4. Books may still lack publisher/details after OpenAlex
        if current.isbn.as_ref().is_some_and(|i| !i.trim().is_empty())
            && (current
                .publisher
                .as_ref()
                .is_none_or(|p| p.trim().is_empty())
                || current.title.trim().is_empty())
        {
            if !already_queried(&traces, "google_books")
                && self.providers.contains_key("google_books")
            {
                self.try_lookup_and_merge("google_books", &mut current, &mut traces, &mut warnings)
                    .await;
            }
            if missing_core_metadata(&current)
                && !already_queried(&traces, "open_library")
                && self.providers.contains_key("open_library")
            {
                self.try_lookup_and_merge("open_library", &mut current, &mut traces, &mut warnings)
                    .await;
            }
        }

        sync_identifiers(&mut current);

        Ok(EnrichOutcome {
            metadata: current,
            traces,
            warnings,
        })
    }
}

pub fn supported_providers() -> Vec<&'static str> {
    vec![
        "openalex",
        "crossref",
        "pubmed",
        "semantic_scholar",
        "dblp",
        "google_books",
        "open_library",
    ]
}

pub fn missing_core_metadata(m: &CanonicalMetadata) -> bool {
    m.title.trim().is_empty() || m.authors.is_empty() || m.year.is_none()
}

pub fn already_queried(traces: &[ProviderTrace], provider: &str) -> bool {
    traces.iter().any(|t| t.provider == provider)
}

pub fn plausible_title_match(seed: &CanonicalMetadata, candidate: &CanonicalMetadata) -> bool {
    if seed.year.is_some() && candidate.year.is_some() && seed.year != candidate.year {
        return false;
    }

    let tokens = |s: &str| -> std::collections::HashSet<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 1)
            .map(|w| w.to_lowercase())
            .collect()
    };

    let a = tokens(&seed.title);
    let b = tokens(&candidate.title);

    if a.is_empty() || b.is_empty() {
        return false;
    }

    let inter = a.intersection(&b).count();
    let union = a.len() + b.len() - inter;

    if union == 0 {
        return false;
    }

    (inter as f64 / union as f64) >= 0.50
}

pub fn stamp_provider_provenance(meta: &mut CanonicalMetadata, provider: &str) {
    let check_and_insert = |map: &mut std::collections::BTreeMap<String, FieldProvenance>,
                            key: &str,
                            is_empty: bool| {
        if !is_empty && !map.contains_key(key) {
            map.insert(
                key.to_string(),
                FieldProvenance {
                    source: provider.to_string(),
                    field: key.to_string(),
                },
            );
        }
    };

    check_and_insert(&mut meta.provenance, "title", meta.title.trim().is_empty());
    check_and_insert(&mut meta.provenance, "authors", meta.authors.is_empty());
    check_and_insert(
        &mut meta.provenance,
        "journal",
        meta.journal.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(&mut meta.provenance, "year", meta.year.is_none());
    check_and_insert(
        &mut meta.provenance,
        "doi",
        meta.doi.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "abstract_text",
        meta.abstract_text
            .as_ref()
            .is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(&mut meta.provenance, "topics", meta.topics.is_empty());
    check_and_insert(
        &mut meta.provenance,
        "oa_pdf_url",
        meta.oa_pdf_url.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "source_type",
        meta.source_type
            .as_ref()
            .is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "volume",
        meta.volume.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "issue",
        meta.issue.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "pages",
        meta.pages.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "publisher",
        meta.publisher.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "issn",
        meta.issn.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "isbn",
        meta.isbn.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "url",
        meta.url.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(&mut meta.provenance, "editors", meta.editors.is_empty());
    check_and_insert(
        &mut meta.provenance,
        "cited_by_count",
        meta.cited_by_count.is_none(),
    );
    check_and_insert(
        &mut meta.provenance,
        "language",
        meta.language.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "date",
        meta.date.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "pmid",
        meta.pmid.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "pmcid",
        meta.pmcid.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "arxiv_id",
        meta.arxiv_id.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "conference_name",
        meta.conference_name
            .as_ref()
            .is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "series",
        meta.series.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "place",
        meta.place.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "journal_abbreviation",
        meta.journal_abbreviation
            .as_ref()
            .is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "number_of_pages",
        meta.number_of_pages.is_none(),
    );
    check_and_insert(
        &mut meta.provenance,
        "short_title",
        meta.short_title
            .as_ref()
            .is_none_or(|s| s.trim().is_empty()),
    );
    check_and_insert(
        &mut meta.provenance,
        "rights",
        meta.rights.as_ref().is_none_or(|s| s.trim().is_empty()),
    );
}

pub fn redact_trace_url(raw: &str) -> String {
    if let Ok(mut u) = url::Url::parse(raw) {
        let pairs: Vec<(String, String)> = u
            .query_pairs()
            .map(|(k, v)| {
                if matches!(
                    k.to_ascii_lowercase().as_str(),
                    "api_key" | "key" | "token" | "access_token"
                ) {
                    (k.into_owned(), "REDACTED".to_string())
                } else {
                    (k.into_owned(), v.into_owned())
                }
            })
            .collect();

        u.set_query(None);
        if !pairs.is_empty() {
            let mut ser = u.query_pairs_mut();
            for (k, v) in pairs {
                ser.append_pair(&k, &v);
            }
        }
        u.to_string()
    } else {
        "[invalid-url]".to_string()
    }
}
