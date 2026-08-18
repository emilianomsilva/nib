use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

#[derive(serde::Deserialize, Default)]
pub struct CitationQueryParams {
    pub item_id: Option<i64>,
}

/// GET /citations
pub async fn get_citations(
    State(svc): State<Arc<dyn Service>>,
    Query(params): Query<CitationQueryParams>,
) -> Result<Json<Vec<CitationEdgeDTO>>, ApiError> {
    let item_id = params
        .item_id
        .ok_or_else(|| ApiError::BadRequest("item_id query parameter is required".to_string()))?;
    if item_id <= 0 {
        return Err(ApiError::BadRequest(
            "item_id must be a positive integer".to_string(),
        ));
    }

    let list = svc.list_citations_for_item(item_id).await?;
    let dtos = list.into_iter().map(to_citation_edge_dto).collect();
    Ok(Json(dtos))
}

/// POST /citations
pub async fn post_citations(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<CitationInputDTO>,
) -> Result<impl IntoResponse, ApiError> {
    if dto.citing_item_id <= 0 || dto.cited_item_id <= 0 {
        return Err(ApiError::BadRequest(
            "valid citing_item_id and cited_item_id required".to_string(),
        ));
    }

    let edge = svc
        .create_citation_edge(dto.citing_item_id, dto.cited_item_id)
        .await?;
    Ok((StatusCode::CREATED, Json(to_citation_edge_dto(edge))))
}

/// GET /citations/{id}
pub async fn get_citation(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<CitationEdgeDTO>, ApiError> {
    let edge = svc
        .get_citation_edge(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("citation {id}")))?;
    Ok(Json(to_citation_edge_dto(edge)))
}

/// DELETE /citations/{id}
pub async fn delete_citation(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_citation_edge(id).await? {
        return Err(ApiError::NotFound(format!("citation {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}
