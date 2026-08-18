use axum::body::Body;
use axum::extract::{FromRequest, Multipart, Path, Request, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

pub async fn get_item_attachments(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<AttachmentDTO>>, ApiError> {
    let list = svc.list_attachments(id).await?;
    Ok(Json(list.into_iter().map(to_attachment_dto).collect()))
}

pub async fn post_item_attachments(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    headers: axum::http::HeaderMap,
    request: Request,
) -> Result<impl IntoResponse, ApiError> {
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let (file_name, data) = if content_type.starts_with("multipart/form-data") {
        let mut multipart = Multipart::from_request(request, &())
            .await
            .map_err(|err| ApiError::BadRequest(format!("multipart error: {err}")))?;
        let mut name = "attachment.bin".to_string();
        let mut content = Vec::new();
        if let Some(field) = multipart
            .next_field()
            .await
            .map_err(|err| ApiError::BadRequest(format!("multipart field error: {err}")))?
        {
            if let Some(file_name) = field.file_name() {
                name = file_name.to_string();
            }
            content = field
                .bytes()
                .await
                .map_err(|err| ApiError::BadRequest(format!("failed reading bytes: {err}")))?
                .to_vec();
        }
        (name, content)
    } else {
        let bytes = axum::body::to_bytes(request.into_body(), 256 * 1024 * 1024)
            .await
            .map_err(|_| ApiError::PayloadTooLarge("request body exceeds limit".to_string()))?;
        ("attachment.bin".to_string(), bytes.to_vec())
    };

    if data.is_empty() {
        return Err(ApiError::BadRequest(
            "attachment content is empty".to_string(),
        ));
    }
    let result = svc.upload_attachment(id, &file_name, &data).await?;
    Ok((
        StatusCode::CREATED,
        Json(to_attachment_dto(result.attachment)),
    ))
}

pub async fn get_attachment(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<AttachmentDTO>, ApiError> {
    let att = svc
        .get_attachment(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("attachment {id}")))?;
    Ok(Json(to_attachment_dto(att)))
}

pub async fn get_attachment_file(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Response, ApiError> {
    let (file_path, att) = svc.download_attachment(id).await?;
    let bytes = std::fs::read(&file_path).map_err(|err| ApiError::Internal(err.to_string()))?;
    let mime = att
        .mime_type
        .unwrap_or_else(|| "application/octet-stream".to_string());
    let filename = file_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, mime)
        .header(CONTENT_LENGTH, bytes.len().to_string())
        .header(
            CONTENT_DISPOSITION,
            format!("inline; filename=\"{filename}\""),
        )
        .body(Body::from(bytes))
        .map_err(|err| ApiError::Internal(err.to_string()))
}

pub async fn post_attachment_open(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    svc.open_attachment(id).await?;
    Ok(Json(serde_json::json!({ "status": "ok" })))
}

pub async fn delete_attachment(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_attachment(id).await? {
        return Err(ApiError::NotFound(format!("attachment {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}
