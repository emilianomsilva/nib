use axum::body::Body;
use axum::extract::State;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use nib_app::Service;
use std::sync::Arc;

use crate::dto::*;
use crate::error::ApiError;

/// POST /import
pub async fn post_import(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<ImportRequestDTO>,
) -> Result<Json<ImportResponseDTO>, ApiError> {
    let records = dto
        .records
        .into_iter()
        .map(|r| LibraryItemInput {
            sha256: r.sha256,
            document_type: r.document_type,
            title: r.title,
            authors: r.authors,
            year: r.year.and_then(|year| i32::try_from(year).ok()),
            doi: r.doi,
            isbn: r.isbn,
            arxiv_id: r.arxiv_id,
            pmid: r.pmid,
            pmcid: r.pmcid,
            abstract_text: r.abstract_text,
            journal: r.journal,
            volume: r.volume,
            issue: r.issue,
            pages: r.pages,
            publisher: r.publisher,
            url: r.url,
            starred: Some(r.starred),
            tags: Some(r.tags),
            expected_version: r.expected_version,
        })
        .collect();

    let res = if let Some(content) = dto.content {
        svc.import_content(ImportContentRequest {
            format: dto.format,
            content: content.into_bytes(),
            source_path: None,
        })
        .await?
    } else {
        svc.import_items(ImportRequest {
            format: dto.format,
            records,
        })
        .await?
    };
    Ok(Json(ImportResponseDTO {
        imported_count: res.imported_count as i64,
        errors: res.errors,
        diagnostics: res
            .diagnostics
            .into_iter()
            .map(|diagnostic| ImportDiagnosticDTO {
                record: diagnostic.record,
                code: diagnostic.code,
                message: diagnostic.message,
            })
            .collect(),
    }))
}

/// POST /export
pub async fn post_export(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<ExportRequestDTO>,
) -> Result<Json<ExportResponseDTO>, ApiError> {
    let req = ExportRequest {
        format: dto.format,
        item_ids: dto.item_ids,
    };
    let res = svc.export_items(req).await?;
    Ok(Json(ExportResponseDTO {
        format: res.format,
        content: res.content,
        warnings: res.warnings,
    }))
}

/// GET /backup/export
pub async fn get_backup_export(State(svc): State<Arc<dyn Service>>) -> Result<Response, ApiError> {
    let bytes = svc.export_backup().await?;
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(
            CONTENT_DISPOSITION,
            "attachment; filename=\"nib-backup.nib\"",
        )
        .body(Body::from(bytes))
        .map_err(|error| ApiError::Internal(format!("could not build backup response: {error}")))
}

/// POST /cite
pub async fn post_cite(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<CiteRequestDTO>,
) -> Result<Json<CiteResponseDTO>, ApiError> {
    if dto.item_id <= 0 {
        return Err(ApiError::BadRequest(
            "item_id must be a positive integer".to_string(),
        ));
    }

    let req = CiteRequest {
        item_id: dto.item_id,
        style: dto.style,
    };
    let res = svc.cite_item(req).await?;
    Ok(Json(CiteResponseDTO {
        style: res.style,
        citation: res.citation,
    }))
}
