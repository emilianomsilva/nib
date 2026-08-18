use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

/// GET /tags
pub async fn get_tags(State(svc): State<Arc<dyn Service>>) -> Result<Json<Vec<TagDTO>>, ApiError> {
    let list = svc.list_tags().await?;
    let dtos = list.into_iter().map(to_tag_dto).collect();
    Ok(Json(dtos))
}

/// POST /tags
pub async fn post_tags(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<TagInputDTO>,
) -> Result<impl IntoResponse, ApiError> {
    if dto.name.trim().is_empty() {
        return Err(ApiError::BadRequest("tag name cannot be empty".to_string()));
    }

    let tag = svc.create_tag(&dto.name).await?;
    Ok((StatusCode::CREATED, Json(to_tag_dto(tag))))
}

/// DELETE /tags/{id}
pub async fn delete_tag(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_tag(id).await? {
        return Err(ApiError::NotFound(format!("tag {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// POST /items/{id}/tags/{tag_id}
pub async fn post_item_tag(
    State(svc): State<Arc<dyn Service>>,
    Path((id, tag_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    svc.add_tag_to_item(id, tag_id).await?;
    Ok(StatusCode::OK)
}

/// DELETE /items/{id}/tags/{tag_id}
pub async fn delete_item_tag(
    State(svc): State<Arc<dyn Service>>,
    Path((id, tag_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    svc.remove_tag_from_item(id, tag_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /items/{id}/tags
pub async fn get_item_tags(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<TagDTO>>, ApiError> {
    let list = svc.list_item_tags(id).await?;
    let dtos = list.into_iter().map(to_tag_dto).collect();
    Ok(Json(dtos))
}
