use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;
use toth_app::{CollectionInput, Service};

use crate::dto::*;
use crate::error::ApiError;

pub async fn get_collections(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<Vec<CollectionDTO>>, ApiError> {
    let list = svc.list_collections().await?;
    Ok(Json(list.into_iter().map(to_collection_dto).collect()))
}

pub async fn post_collections(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<CollectionInputDTO>,
) -> Result<impl IntoResponse, ApiError> {
    let col = svc
        .create_collection(CollectionInput {
            name: dto.name,
            description: dto.description,
            parent_id: dto.parent_id,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(to_collection_dto(col))))
}

pub async fn get_collection(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<CollectionDTO>, ApiError> {
    let col = svc
        .get_collection(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("collection {id}")))?;
    Ok(Json(to_collection_dto(col)))
}

pub async fn delete_collection(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_collection(id).await? {
        return Err(ApiError::NotFound(format!("collection {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn post_collection_item(
    State(svc): State<Arc<dyn Service>>,
    Path((id, item_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    svc.add_item_to_collection(item_id, id).await?;
    Ok(StatusCode::OK)
}

pub async fn delete_collection_item(
    State(svc): State<Arc<dyn Service>>,
    Path((id, item_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    svc.remove_item_from_collection(item_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_item_collections(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<CollectionDTO>>, ApiError> {
    let list = svc.list_item_collections(id).await?;
    Ok(Json(list.into_iter().map(to_collection_dto).collect()))
}
