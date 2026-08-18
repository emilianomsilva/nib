use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;
use toth_app::{AnnotationInput, Service};

use crate::dto::*;
use crate::error::ApiError;

#[derive(serde::Deserialize, Default)]
pub struct AnnotationQueryParams {
    pub item_id: Option<i64>,
}

pub async fn get_annotations(
    State(svc): State<Arc<dyn Service>>,
    Query(params): Query<AnnotationQueryParams>,
) -> Result<Json<Vec<AnnotationDTO>>, ApiError> {
    let item_id = params
        .item_id
        .ok_or_else(|| ApiError::BadRequest("item_id query parameter is required".to_string()))?;
    let list = svc.list_annotations_for_item(item_id).await?;
    Ok(Json(list.into_iter().map(to_annotation_dto).collect()))
}

pub async fn post_annotations(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<AnnotationInputDTO>,
) -> Result<impl IntoResponse, ApiError> {
    let ann = svc
        .create_annotation(AnnotationInput {
            item_id: dto.item_id,
            page: dto.page,
            highlight: dto.highlight,
            comment: dto.comment,
            bbox_json: dto.bbox_json,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(to_annotation_dto(ann))))
}

pub async fn get_annotation(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<AnnotationDTO>, ApiError> {
    let ann = svc
        .get_annotation(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("annotation {id}")))?;
    Ok(Json(to_annotation_dto(ann)))
}

pub async fn delete_annotation(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_annotation(id).await? {
        return Err(ApiError::NotFound(format!("annotation {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}
