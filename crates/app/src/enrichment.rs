use std::collections::HashMap;
use std::sync::Arc;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use toth_enrich::EnrichmentEngine;
use toth_etl::metadata::CanonicalMetadata;

use crate::error::AppError;
use crate::library::{get_item, update_item_metadata, LibraryItem};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnrichmentPreviewRequest {
    pub item_id: i64,
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichmentApplyRequest {
    pub item_id: i64,
    pub run_id: i64,
    pub fields: Vec<String>,
    pub expected_version: Option<i64>,
    #[serde(default)]
    pub force_locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichmentFieldChange {
    pub field: String,
    pub before: Option<serde_json::Value>,
    pub candidate: Option<serde_json::Value>,
    pub action: String, // "added", "changed", "unchanged", "locked"
    pub source: Option<String>,
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichmentReport {
    pub run_id: i64,
    pub item_id: i64,
    pub canonical_provider: String,
    pub requested_provider: String,
    pub providers_queried: Vec<String>,
    pub mode: String,
    pub fields: Vec<EnrichmentFieldChange>,
    pub warnings: Vec<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichResult {
    pub item: Option<LibraryItem>,
    pub metadata: CanonicalMetadata,
    pub warnings: Vec<String>,
    pub report: Option<EnrichmentReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichmentApplyResult {
    pub item: LibraryItem,
    pub report: EnrichmentReport,
    pub applied_fields: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnrichMetadataRequest {
    pub doi: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichMetadataResult {
    pub metadata: CanonicalMetadata,
    pub warnings: Vec<String>,
    pub providers_queried: Vec<String>,
}

pub async fn enrich_metadata(
    engine: &EnrichmentEngine,
    req: EnrichMetadataRequest,
) -> Result<EnrichMetadataResult, AppError> {
    let mut metadata = toth_codec::empty_canonical_metadata();
    metadata.title = req.title.trim().to_string();
    metadata.doi = if req.doi.trim().is_empty() {
        None
    } else {
        Some(req.doi.trim().to_string())
    };

    if metadata.title.is_empty() && metadata.doi.is_none() {
        return Err(AppError::InvalidInput(
            "title or doi is required for enrichment".to_string(),
        ));
    }

    let outcome = engine.enrich(&metadata).await?;
    let providers_queried = outcome
        .traces
        .iter()
        .map(|trace| trace.provider.clone())
        .collect();

    Ok(EnrichMetadataResult {
        metadata: outcome.metadata,
        warnings: outcome.warnings,
        providers_queried,
    })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnrichAllStats {
    pub total_items: usize,
    pub enriched_items: usize,
    pub unchanged_items: usize,
    pub failed_items: usize,
}

pub fn enrichment_history(
    conn: &Connection,
    item_id: i64,
    limit: usize,
) -> Result<Vec<EnrichmentReport>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, report_json, created_at FROM enrichment_runs WHERE item_id = ? ORDER BY id DESC LIMIT ?",
    )?;
    let rows = stmt.query_map(params![item_id, limit.clamp(1, 500) as i64], |row| {
        let id: i64 = row.get(0)?;
        let raw: String = row.get(1)?;
        let created_at: Option<String> = row.get(2)?;
        let mut report: EnrichmentReport = serde_json::from_str(&raw).map_err(|err| {
            rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(err))
        })?;
        report.run_id = id;
        report.created_at = created_at;
        Ok(report)
    })?;
    let mut reports = Vec::new();
    for row in rows {
        reports.push(row?);
    }
    Ok(reports)
}

pub async fn preview_enrichment(
    conn: &mut Connection,
    engine: &EnrichmentEngine,
    req: EnrichmentPreviewRequest,
) -> Result<EnrichResult, AppError> {
    let item = get_item(conn, req.item_id)?
        .ok_or_else(|| AppError::NotFound(format!("item {}", req.item_id)))?;

    let meta = if let Some(c_json) = &item.canonical_json {
        serde_json::from_str::<CanonicalMetadata>(c_json)
            .unwrap_or_else(|_| crate::library::canonical_from_item(&item))
    } else {
        crate::library::canonical_from_item(&item)
    };

    let field_locks: HashMap<String, bool> = item
        .field_locks_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    let requested_provider = req
        .provider
        .as_deref()
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();
    let (candidate, warnings, providers_queried) =
        if requested_provider.is_empty() || requested_provider == "auto" {
            let outcome = engine.enrich(&meta).await?;
            let providers_queried = outcome
                .traces
                .iter()
                .map(|trace| trace.provider.clone())
                .collect();
            (outcome.metadata, outcome.warnings, providers_queried)
        } else {
            let (candidate, traces) = engine
                .lookup_provider_with_trace(&requested_provider, &meta)
                .await?;
            let providers_queried = traces.iter().map(|trace| trace.provider.clone()).collect();
            let candidate = candidate.unwrap_or_else(|| meta.clone());
            let mut warnings = Vec::new();
            if candidate == meta {
                warnings.push(format!(
                    "provider {requested_provider} returned no metadata candidate"
                ));
            }
            (candidate, warnings, providers_queried)
        };
    let fields = compute_field_diffs(&meta, &candidate, &field_locks);

    let report_before_insert = EnrichmentReport {
        run_id: 0,
        item_id: item.id,
        canonical_provider: "openalex".to_string(),
        requested_provider: if requested_provider.is_empty() {
            "auto".to_string()
        } else {
            requested_provider.clone()
        },
        providers_queried,
        mode: "preview".to_string(),
        fields,
        warnings: warnings.clone(),
        created_at: None,
    };

    let before_json = serde_json::to_string(&meta)?;
    let candidate_json = serde_json::to_string(&candidate)?;
    let report_json = serde_json::to_string(&report_before_insert)?;

    conn.execute(
        r#"INSERT INTO enrichment_runs (
            item_id, provider, mode, status,
            before_json, candidate_json, report_json
        ) VALUES (?, ?, 'preview', 'pending', ?, ?, ?);"#,
        params![
            item.id,
            if requested_provider.is_empty() {
                "auto"
            } else {
                requested_provider.as_str()
            },
            before_json,
            candidate_json,
            report_json
        ],
    )?;

    let run_id = conn.last_insert_rowid();

    let mut report = report_before_insert;
    report.run_id = run_id;

    Ok(EnrichResult {
        item: Some(item),
        metadata: candidate,
        warnings,
        report: Some(report),
    })
}

pub fn apply_enrichment(
    conn: &mut Connection,
    req: EnrichmentApplyRequest,
) -> Result<EnrichmentApplyResult, AppError> {
    let (item_id, status, before_json, candidate_json, report_json): (
        i64,
        String,
        String,
        String,
        String,
    ) = conn.query_row(
        r#"SELECT item_id, status, before_json, candidate_json, report_json
           FROM enrichment_runs WHERE id = ?"#,
        params![req.run_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;

    if item_id != req.item_id {
        return Err(AppError::InvalidInput(format!(
            "run {} does not match item {}",
            req.run_id, req.item_id
        )));
    }

    if status != "pending" {
        return Err(AppError::Conflict(format!(
            "enrichment run {} status is {}",
            req.run_id, status
        )));
    }

    let item =
        get_item(conn, item_id)?.ok_or_else(|| AppError::NotFound(format!("item {item_id}")))?;

    if let Some(expected_ver) = req.expected_version {
        if item.version != expected_ver {
            return Err(AppError::Conflict(format!(
                "item version mismatch: expected {}, found {}",
                expected_ver, item.version
            )));
        }
    }

    let field_locks: HashMap<String, bool> = item
        .field_locks_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    let mut meta: CanonicalMetadata = serde_json::from_str(&before_json)?;
    let candidate: CanonicalMetadata = serde_json::from_str(&candidate_json)?;
    let mut applied_fields = Vec::new();

    for field in &req.fields {
        let is_locked = field_locks.get(field).copied().unwrap_or(false);
        if is_locked && !req.force_locked {
            continue;
        }

        match field.as_str() {
            "title" => {
                if !candidate.title.is_empty() {
                    meta.title = candidate.title.clone();
                    applied_fields.push("title".to_string());
                }
            }
            "authors" => {
                if !candidate.authors.is_empty() {
                    meta.authors = candidate.authors.clone();
                    applied_fields.push("authors".to_string());
                }
            }
            "year" => {
                if candidate.year.is_some() {
                    meta.year = candidate.year;
                    applied_fields.push("year".to_string());
                }
            }
            "doi" => {
                if candidate.doi.is_some() {
                    meta.doi = candidate.doi.clone();
                    applied_fields.push("doi".to_string());
                }
            }
            "isbn" => {
                if candidate.isbn.is_some() {
                    meta.isbn = candidate.isbn.clone();
                    applied_fields.push("isbn".to_string());
                }
            }
            "arxiv_id" => {
                if candidate.arxiv_id.is_some() {
                    meta.arxiv_id = candidate.arxiv_id.clone();
                    applied_fields.push("arxiv_id".to_string());
                }
            }
            "pmid" => {
                if candidate.pmid.is_some() {
                    meta.pmid = candidate.pmid.clone();
                    applied_fields.push("pmid".to_string());
                }
            }
            "pmcid" => {
                if candidate.pmcid.is_some() {
                    meta.pmcid = candidate.pmcid.clone();
                    applied_fields.push("pmcid".to_string());
                }
            }
            "abstract_text" => {
                if candidate.abstract_text.is_some() {
                    meta.abstract_text = candidate.abstract_text.clone();
                    applied_fields.push("abstract_text".to_string());
                }
            }
            "journal" => {
                if candidate.journal.is_some() {
                    meta.journal = candidate.journal.clone();
                    applied_fields.push("journal".to_string());
                }
            }
            "volume" => {
                if candidate.volume.is_some() {
                    meta.volume = candidate.volume.clone();
                    applied_fields.push("volume".to_string());
                }
            }
            "issue" => {
                if candidate.issue.is_some() {
                    meta.issue = candidate.issue.clone();
                    applied_fields.push("issue".to_string());
                }
            }
            "pages" => {
                if candidate.pages.is_some() {
                    meta.pages = candidate.pages.clone();
                    applied_fields.push("pages".to_string());
                }
            }
            "publisher" => {
                if candidate.publisher.is_some() {
                    meta.publisher = candidate.publisher.clone();
                    applied_fields.push("publisher".to_string());
                }
            }
            "url" => {
                if candidate.url.is_some() {
                    meta.url = candidate.url.clone();
                    applied_fields.push("url".to_string());
                }
            }
            "topics" if !candidate.topics.is_empty() => {
                meta.topics = candidate.topics.clone();
                applied_fields.push("topics".to_string());
            }
            "topics" => {}
            _ => {}
        }
    }

    let (updated_item, _) = update_item_metadata(conn, item_id, &meta, Some(item.version))?;

    let applied_json = serde_json::to_string(&applied_fields)?;
    conn.execute(
        r#"UPDATE enrichment_runs SET
            status = 'applied',
            applied_json = ?,
            applied_at = CURRENT_TIMESTAMP
        WHERE id = ?;"#,
        params![applied_json, req.run_id],
    )?;

    let report: EnrichmentReport = serde_json::from_str(&report_json).unwrap_or(EnrichmentReport {
        run_id: req.run_id,
        item_id,
        canonical_provider: "openalex".to_string(),
        requested_provider: "auto".to_string(),
        providers_queried: Vec::new(),
        mode: "apply".to_string(),
        fields: Vec::new(),
        warnings: Vec::new(),
        created_at: None,
    });

    Ok(EnrichmentApplyResult {
        item: updated_item,
        report,
        applied_fields,
    })
}

pub async fn enrich_all(
    conn: &mut Connection,
    engine: Arc<EnrichmentEngine>,
    provider: Option<&str>,
) -> Result<EnrichAllStats, AppError> {
    let mut stats = EnrichAllStats::default();

    let items = crate::library::list_items(
        conn,
        crate::library::Pagination {
            limit: 50_000,
            offset: 0,
        },
    )?;
    stats.total_items = items.len();

    let requested_provider = provider.unwrap_or("auto").trim().to_ascii_lowercase();

    for item in items {
        let meta = if let Some(c_json) = &item.canonical_json {
            serde_json::from_str::<CanonicalMetadata>(c_json)
                .unwrap_or_else(|_| crate::library::canonical_from_item(&item))
        } else {
            crate::library::canonical_from_item(&item)
        };

        let enriched_meta_res = if requested_provider.is_empty() || requested_provider == "auto" {
            engine.enrich(&meta).await.map(|outcome| outcome.metadata)
        } else {
            match engine.lookup_provider(&requested_provider, &meta).await {
                Ok(Some(candidate)) => Ok(candidate),
                Ok(None) => Ok(meta.clone()),
                Err(e) => Err(e),
            }
        };

        match enriched_meta_res {
            Ok(enriched_meta) => {
                if enriched_meta == meta {
                    stats.unchanged_items += 1;
                    continue;
                }
                if let Ok((_, _)) =
                    update_item_metadata(conn, item.id, &enriched_meta, Some(item.version))
                {
                    stats.enriched_items += 1;
                } else {
                    stats.failed_items += 1;
                }
            }
            Err(_) => {
                stats.failed_items += 1;
            }
        }
    }

    Ok(stats)
}

fn compute_field_diffs(
    current: &CanonicalMetadata,
    candidate: &CanonicalMetadata,
    locks: &HashMap<String, bool>,
) -> Vec<EnrichmentFieldChange> {
    let mut changes = Vec::new();

    let check_str =
        |name: &str, cur: Option<&str>, cand: Option<&str>| -> Option<EnrichmentFieldChange> {
            let cur_val = cur.unwrap_or("").trim();
            let cand_val = cand.unwrap_or("").trim();
            let locked = locks.get(name).copied().unwrap_or(false);

            if cand_val.is_empty() {
                return None;
            }

            let (action, before) = if cur_val.is_empty() {
                ("added".to_string(), None)
            } else if cur_val == cand_val {
                ("unchanged".to_string(), Some(serde_json::json!(cur_val)))
            } else if locked {
                ("locked".to_string(), Some(serde_json::json!(cur_val)))
            } else {
                ("changed".to_string(), Some(serde_json::json!(cur_val)))
            };

            Some(EnrichmentFieldChange {
                field: name.to_string(),
                before,
                candidate: Some(serde_json::json!(cand_val)),
                action,
                source: Some("enrichment".to_string()),
                locked,
            })
        };

    if let Some(c) = check_str("title", Some(&current.title), Some(&candidate.title)) {
        changes.push(c);
    }
    if let Some(c) = check_str("doi", current.doi.as_deref(), candidate.doi.as_deref()) {
        changes.push(c);
    }
    if let Some(c) = check_str("isbn", current.isbn.as_deref(), candidate.isbn.as_deref()) {
        changes.push(c);
    }
    if let Some(c) = check_str(
        "arxiv_id",
        current.arxiv_id.as_deref(),
        candidate.arxiv_id.as_deref(),
    ) {
        changes.push(c);
    }
    if let Some(c) = check_str("pmid", current.pmid.as_deref(), candidate.pmid.as_deref()) {
        changes.push(c);
    }
    if let Some(c) = check_str(
        "pmcid",
        current.pmcid.as_deref(),
        candidate.pmcid.as_deref(),
    ) {
        changes.push(c);
    }
    if let Some(c) = check_str(
        "abstract_text",
        current.abstract_text.as_deref(),
        candidate.abstract_text.as_deref(),
    ) {
        changes.push(c);
    }
    if let Some(c) = check_str(
        "journal",
        current.journal.as_deref(),
        candidate.journal.as_deref(),
    ) {
        changes.push(c);
    }
    if let Some(c) = check_str(
        "publisher",
        current.publisher.as_deref(),
        candidate.publisher.as_deref(),
    ) {
        changes.push(c);
    }

    if !candidate.authors.is_empty() {
        let locked = locks.get("authors").copied().unwrap_or(false);
        let action = if current.authors.is_empty() {
            "added".to_string()
        } else if current.authors == candidate.authors {
            "unchanged".to_string()
        } else if locked {
            "locked".to_string()
        } else {
            "changed".to_string()
        };
        changes.push(EnrichmentFieldChange {
            field: "authors".to_string(),
            before: if current.authors.is_empty() {
                None
            } else {
                Some(serde_json::json!(current.authors))
            },
            candidate: Some(serde_json::json!(candidate.authors)),
            action,
            source: Some("enrichment".to_string()),
            locked,
        });
    }

    if let Some(cand_yr) = candidate.year {
        let locked = locks.get("year").copied().unwrap_or(false);
        let action = if current.year.is_none() {
            "added".to_string()
        } else if current.year == Some(cand_yr) {
            "unchanged".to_string()
        } else if locked {
            "locked".to_string()
        } else {
            "changed".to_string()
        };
        changes.push(EnrichmentFieldChange {
            field: "year".to_string(),
            before: current.year.map(|y| serde_json::json!(y)),
            candidate: Some(serde_json::json!(cand_yr)),
            action,
            source: Some("enrichment".to_string()),
            locked,
        });
    }

    changes
}
