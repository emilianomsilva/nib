use axum::extract::{Path, State};
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

/// POST /maintenance/filename-proposals
pub async fn post_filename_proposals(
    State(svc): State<Arc<dyn Service>>,
    Json(req): Json<FilenameProposalPreviewRequest>,
) -> Result<Json<FilenameProposalPreview>, ApiError> {
    let res = svc.preview_filename_proposals(req).await?;
    Ok(Json(res))
}

/// POST /maintenance/filename-proposals/apply
pub async fn post_filename_proposals_apply(
    State(svc): State<Arc<dyn Service>>,
    Json(req): Json<FilenameProposalApplyRequest>,
) -> Result<Json<FilenameProposalApplyResult>, ApiError> {
    let res = svc.apply_filename_proposals(req).await?;
    Ok(Json(res))
}

/// POST /maintenance/blob-gc
pub async fn post_blob_gc(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<BlobGcRequestDTO>,
) -> Result<Json<BlobGcResult>, ApiError> {
    let res = svc.blob_gc(dto.apply).await?;
    Ok(Json(res))
}

/// POST /maintenance/purge
pub async fn post_purge(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<PurgeRequestDTO>,
) -> Result<Json<PurgeReport>, ApiError> {
    let res = svc.purge(dto.confirm).await?;
    Ok(Json(res))
}

/// GET /maintenance/file-operations/{operation_id}
pub async fn get_file_operation_status(
    State(svc): State<Arc<dyn Service>>,
    Path(operation_id): Path<String>,
) -> Result<Json<FileOperationStatus>, ApiError> {
    let res = svc
        .get_file_operation(&operation_id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("file operation {operation_id}")))?;
    Ok(Json(res))
}
