use axum::extract::{Path, Query, State};
use axum::Json;
use nib_app::Service;
use std::sync::Arc;

use crate::dto::*;
use crate::error::ApiError;

#[derive(serde::Deserialize, Default)]
pub struct PreviewBody {
    pub provider: Option<String>,
}

#[derive(serde::Deserialize, Default)]
pub struct HistoryParams {
    pub limit: Option<usize>,
}

/// GET /enrichment/providers
pub async fn get_enrichment_providers(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let providers = svc.get_enrichment_providers().await?;
    Ok(Json(serde_json::json!({
        "canonical_provider": "openalex",
        "providers": providers,
    })))
}

/// POST /items/{id}/enrichment/preview
pub async fn post_enrichment_preview(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    body: Option<Json<PreviewBody>>,
) -> Result<Json<EnrichResult>, ApiError> {
    let provider = body.and_then(|b| b.provider.clone());
    let req = EnrichmentPreviewRequest {
        item_id: id,
        provider,
    };
    let res = svc.preview_enrichment(req).await?;
    Ok(Json(res))
}

/// POST /items/{id}/enrichment/apply
pub async fn post_enrichment_apply(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    Json(dto): Json<EnrichmentApplyRequest>,
) -> Result<Json<EnrichmentApplyResult>, ApiError> {
    let mut req = dto;
    req.item_id = id;
    let res = svc.apply_enrichment(req).await?;
    Ok(Json(res))
}

/// GET /items/{id}/enrichment/history
pub async fn get_enrichment_history(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    Query(params): Query<HistoryParams>,
) -> Result<Json<Vec<EnrichmentReport>>, ApiError> {
    let limit = params.limit.unwrap_or(50);
    let rows = svc.enrichment_history(id, limit).await?;
    Ok(Json(rows))
}

/// POST /enrich
pub async fn post_enrich(
    State(svc): State<Arc<dyn Service>>,
    Json(req): Json<EnrichMetadataRequest>,
) -> Result<Json<EnrichMetadataResult>, ApiError> {
    let res = svc.enrich_metadata(req).await?;
    Ok(Json(res))
}

/// POST /enrich-all
pub async fn post_enrich_all(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<nib_app::EnrichAllStats>, ApiError> {
    let stats = svc.enrich_all(None).await?;
    Ok(Json(stats))
}
