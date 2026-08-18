use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

#[derive(serde::Deserialize, Default)]
pub struct ProcessingParams {
    pub status: Option<String>,
    pub limit: Option<usize>,
}

#[derive(serde::Deserialize, Default)]
pub struct ChunkQueryParams {
    pub after: Option<i64>,
    pub limit: Option<usize>,
}

/// GET /processing
pub async fn get_processing(
    State(svc): State<Arc<dyn Service>>,
    Query(params): Query<ProcessingParams>,
) -> Result<Json<Vec<ProcessingStateDTO>>, ApiError> {
    let list = svc
        .list_processing_states(params.status.as_deref(), params.limit.unwrap_or(50))
        .await?;
    let dtos = list
        .into_iter()
        .map(|s| ProcessingStateDTO {
            document_id: s.document_id,
            item_id: s.item_id,
            metadata_status: s.metadata_status,
            chunk_status: s.chunk_status,
            chunk_error: s.chunk_error,
            updated_at: s.updated_at,
        })
        .collect();
    Ok(Json(dtos))
}

/// GET /items/{id}/processing
pub async fn get_item_processing(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<ProcessingStateDTO>, ApiError> {
    let state = svc
        .get_processing_state(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("processing state for item {id}")))?;
    Ok(Json(ProcessingStateDTO {
        document_id: state.document_id,
        item_id: state.item_id,
        metadata_status: state.metadata_status,
        chunk_status: state.chunk_status,
        chunk_error: state.chunk_error,
        updated_at: state.updated_at,
    }))
}

/// POST /items/{id}/chunk
pub async fn post_item_chunk(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, ApiError> {
    let job = svc.queue_chunking(id).await?;
    let job = job
        .ok_or_else(|| ApiError::Conflict(format!("item {id} is already queued or unavailable")))?;
    Ok((StatusCode::ACCEPTED, Json(to_job_dto(job))))
}

/// POST /items/{id}/chunk/run
pub async fn post_item_chunk_run(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<ChunkResultDTO>, ApiError> {
    let res = svc.chunk_item(id).await?;
    Ok(Json(ChunkResultDTO {
        item_id: res.item_id,
        chunk_count: res.chunk_count,
        section_count: res.section_count,
        warnings: res.warnings,
        status: res.status,
    }))
}

/// GET /items/{id}/chunks and GET /items/{id}/fulltext
pub async fn get_item_chunks(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    Query(params): Query<ChunkQueryParams>,
) -> Result<Json<ChunkPageDTO>, ApiError> {
    let after = params.after.unwrap_or(0);
    let limit = params.limit.unwrap_or(50);
    let page = svc.list_item_chunks(id, after, limit).await?;

    let chunks = page
        .chunks
        .into_iter()
        .map(|c| ChunkDTO {
            id: c.id,
            document_id: c.document_id,
            item_id: c.item_id,
            revision_id: c.revision_id,
            ordinal: c.ordinal,
            text: c.text,
            section: c.section,
            kind: c.kind,
        })
        .collect();

    Ok(Json(ChunkPageDTO {
        chunks,
        has_more: page.has_more,
        next_after: page.next_after,
    }))
}

/// GET /chunks/{id}
pub async fn get_chunk(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<ChunkDTO>, ApiError> {
    let c = svc
        .get_chunk(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("chunk {id}")))?;
    Ok(Json(ChunkDTO {
        id: c.id,
        document_id: c.document_id,
        item_id: c.item_id,
        revision_id: c.revision_id,
        ordinal: c.ordinal,
        text: c.text,
        section: c.section,
        kind: c.kind,
    }))
}
