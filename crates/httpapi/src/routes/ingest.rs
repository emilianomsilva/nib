use axum::extract::{FromRequest, Multipart, Request, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use base64::Engine;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

/// Helper to parse ingest request from JSON or multipart
async fn parse_ingest_request(
    headers: &axum::http::HeaderMap,
    request: Request,
) -> Result<IngestRequest, ApiError> {
    let content_type = headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if content_type.starts_with("multipart/form-data") {
        let mut multipart = Multipart::from_request(request, &())
            .await
            .map_err(|e| ApiError::BadRequest(format!("multipart error: {}", e)))?;

        let mut req = IngestRequest::default();

        while let Some(field) = multipart
            .next_field()
            .await
            .map_err(|e| ApiError::BadRequest(format!("multipart field error: {}", e)))?
        {
            let name = field.name().unwrap_or("").to_string();
            let file_name = field.file_name().map(|s| s.to_string());

            if name == "file" || file_name.is_some() {
                if req.name.is_empty() {
                    req.name = file_name.unwrap_or_else(|| "upload".to_string());
                }
                let data = field.bytes().await.map_err(|e| {
                    ApiError::BadRequest(format!("failed reading file bytes: {}", e))
                })?;
                req.content = Some(data.to_vec());
            } else if name == "name" {
                let text = field.text().await.unwrap_or_default();
                if !text.is_empty() {
                    req.name = text;
                }
            } else if name == "path" {
                let text = field.text().await.unwrap_or_default();
                if !text.is_empty() {
                    req.path = Some(text);
                }
            } else if name == "external" {
                let text = field.text().await.unwrap_or_default();
                req.external = text == "true" || text == "1";
            } else if name == "no_enrich" {
                let text = field.text().await.unwrap_or_default();
                req.no_enrich = text == "true" || text == "1";
            }
        }

        Ok(req)
    } else {
        let bytes = axum::body::to_bytes(request.into_body(), 256 * 1024 * 1024)
            .await
            .map_err(|_| ApiError::PayloadTooLarge("request body exceeds limit".to_string()))?;

        if bytes.is_empty() {
            return Err(ApiError::BadRequest("empty request body".to_string()));
        }

        let dto: IngestPathRequestDTO = serde_json::from_slice(&bytes)
            .map_err(|e| ApiError::BadRequest(format!("invalid JSON payload: {}", e)))?;

        Ok(IngestRequest {
            name: dto.name.unwrap_or_else(|| "upload".to_string()),
            path: dto.path,
            content: dto
                .content
                .map(|content| {
                    base64::engine::general_purpose::STANDARD
                        .decode(content.as_bytes())
                        .map_err(|error| {
                            ApiError::BadRequest(format!("invalid base64 content: {error}"))
                        })
                })
                .transpose()?,
            external: dto.external,
            no_enrich: dto.no_enrich,
        })
    }
}

/// POST /ingest
pub async fn post_ingest(
    State(svc): State<Arc<dyn Service>>,
    headers: axum::http::HeaderMap,
    request: Request,
) -> Result<impl IntoResponse, ApiError> {
    let req = parse_ingest_request(&headers, request).await?;
    let res = svc.ingest(req).await?;
    Ok((
        StatusCode::OK,
        Json(IngestResponseDTO {
            status: "success".to_string(),
            job_id: res.job_id,
            document_id: res.document_id,
            item_id: res.item_id,
            sha256: res.sha256,
            title: res.title,
            warnings: res.warnings,
            duplicates: res.duplicates,
            chunk_count: res.chunk_count,
            section_count: res.section_count,
            metadata_status: res.metadata_status,
            chunk_status: res.chunk_status,
        }),
    ))
}

/// POST /ingest/analyze
pub async fn post_ingest_analyze(
    State(svc): State<Arc<dyn Service>>,
    headers: axum::http::HeaderMap,
    request: Request,
) -> Result<impl IntoResponse, ApiError> {
    let req = parse_ingest_request(&headers, request).await?;
    let res = svc.analyze(req).await?;
    Ok((
        StatusCode::OK,
        Json(IngestResponseDTO {
            status: "success".to_string(),
            job_id: res.job_id,
            document_id: res.document_id,
            item_id: res.item_id,
            sha256: res.sha256,
            title: res.title,
            warnings: res.warnings,
            duplicates: res.duplicates,
            chunk_count: res.chunk_count,
            section_count: res.section_count,
            metadata_status: res.metadata_status,
            chunk_status: res.chunk_status,
        }),
    ))
}
