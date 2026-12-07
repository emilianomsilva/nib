use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use nib_app::Service;
use std::sync::Arc;
use utoipa::OpenApi;

use crate::dto::*;
use crate::error::ApiError;
use crate::middleware::get_metrics_handle;
use crate::openapi::ApiDoc;

/// GET /health
pub async fn get_health(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<HealthResponseDTO>, ApiError> {
    let health = svc.health().await?;
    Ok(Json(HealthResponseDTO {
        status: health.status,
        version: health.version,
        etl_reachable: health.etl_reachable,
        enrichment_available: health.enrichment_available,
        max_upload_bytes: health.max_upload_bytes,
        search_index_status: health.search_index_status,
        database_info: DatabaseInfoDTO {
            path: health.database_info.path,
            status: health.database_info.status,
        },
    }))
}

/// GET /metrics
pub async fn get_metrics() -> impl IntoResponse {
    let handle = get_metrics_handle();
    let body = handle.render();
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "text/plain; version=0.0.4")
        .body(axum::body::Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// GET /openapi.json
pub async fn get_openapi_json() -> impl IntoResponse {
    let doc = ApiDoc::openapi();
    Json(doc)
}

/// GET /schema
pub async fn get_schema(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<SchemaDescriptor>, ApiError> {
    let schema = svc.get_schema().await?;
    Ok(Json(schema))
}

/// GET /stats
pub async fn get_stats(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<nib_app::StatsResult>, ApiError> {
    let stats = svc.stats().await?;
    Ok(Json(stats))
}

/// GET /database/revision
pub async fn get_database_revision(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(serde_json::json!({
        "revision": svc.database_revision().await?,
    })))
}
