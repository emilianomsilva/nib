use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

#[derive(serde::Deserialize, Default)]
pub struct NoteQueryParams {
    pub item_id: Option<i64>,
}

/// GET /notes
pub async fn get_notes(
    State(svc): State<Arc<dyn Service>>,
    Query(params): Query<NoteQueryParams>,
) -> Result<Json<Vec<NoteDTO>>, ApiError> {
    let item_id = params
        .item_id
        .ok_or_else(|| ApiError::BadRequest("item_id query parameter is required".to_string()))?;
    if item_id <= 0 {
        return Err(ApiError::BadRequest(
            "item_id must be a positive integer".to_string(),
        ));
    }

    let list = svc.list_notes_for_item(item_id).await?;
    let dtos = list.into_iter().map(to_note_dto).collect();
    Ok(Json(dtos))
}

/// POST /notes
pub async fn post_notes(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<NoteInputDTO>,
) -> Result<impl IntoResponse, ApiError> {
    if dto.item_id <= 0 {
        return Err(ApiError::BadRequest(
            "item_id must be a positive integer".to_string(),
        ));
    }

    let note = svc
        .create_note(NoteInput {
            item_id: dto.item_id,
            content: dto.content,
        })
        .await?;

    Ok((StatusCode::CREATED, Json(to_note_dto(note))))
}

/// GET /notes/{id}
pub async fn get_note(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<NoteDTO>, ApiError> {
    let note = svc
        .get_note(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("note {id}")))?;
    Ok(Json(to_note_dto(note)))
}

/// PUT /notes/{id}
pub async fn put_note(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    Json(dto): Json<NoteUpdateDTO>,
) -> Result<Json<NoteDTO>, ApiError> {
    let note = svc.update_note(id, &dto.content).await?;
    Ok(Json(to_note_dto(note)))
}

/// DELETE /notes/{id}
pub async fn delete_note(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_note(id).await? {
        return Err(ApiError::NotFound(format!("note {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}
