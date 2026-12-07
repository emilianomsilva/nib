use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use nib_app::Service;
use nib_etl::metadata::CanonicalMetadata;
use std::sync::Arc;

use crate::dto::*;
use crate::error::ApiError;

#[derive(serde::Deserialize, Default)]
pub struct PageParams {
    pub after: Option<i64>,
    pub limit: Option<usize>,
}

#[derive(serde::Deserialize, Default)]
pub struct MetadataUpdateParams {
    pub expected_version: Option<i64>,
}

fn to_item_input(dto: ItemInputDTO) -> Result<LibraryItemInput, ApiError> {
    let year = dto
        .year
        .map(|year| {
            i32::try_from(year).map_err(|_| {
                ApiError::BadRequest("year is outside the supported range".to_string())
            })
        })
        .transpose()?;

    Ok(LibraryItemInput {
        sha256: dto.sha256,
        document_type: dto.document_type,
        title: dto.title,
        authors: dto.authors,
        year,
        doi: dto.doi,
        isbn: dto.isbn,
        arxiv_id: dto.arxiv_id,
        pmid: dto.pmid,
        pmcid: dto.pmcid,
        abstract_text: dto.abstract_text,
        journal: dto.journal,
        volume: dto.volume,
        issue: dto.issue,
        pages: dto.pages,
        publisher: dto.publisher,
        url: dto.url,
        starred: Some(dto.starred),
        tags: Some(dto.tags),
        expected_version: dto.expected_version,
    })
}

/// GET /items/page
pub async fn get_items_page(
    State(svc): State<Arc<dyn Service>>,
    Query(params): Query<LibraryQueryParams>,
) -> Result<Json<LibraryPageDTO>, ApiError> {
    let page = svc
        .query_items(LibraryQuery {
            limit: params.limit.unwrap_or(50),
            cursor: params.cursor,
            sort: params.sort,
            direction: params.direction,
            document_type: params.doc_type,
            author: params.author,
            year_min: params.year_min,
            year_max: params.year_max,
            tag: params.tag,
            collection_id: params.collection_id,
            starred: params.starred,
        })
        .await?;
    Ok(Json(LibraryPageDTO {
        items: page.items.into_iter().map(to_item_dto).collect(),
        next_cursor: page.next_cursor,
        has_more: page.has_more,
        total_count: page.total_count,
    }))
}

/// GET /items
pub async fn get_items(
    State(svc): State<Arc<dyn Service>>,
    Query(params): Query<LibraryQueryParams>,
) -> Result<Json<LibraryPageDTO>, ApiError> {
    let page = svc
        .query_items(LibraryQuery {
            limit: params.limit.unwrap_or(50),
            cursor: params.cursor,
            sort: params.sort,
            direction: params.direction,
            document_type: params.doc_type,
            author: params.author,
            year_min: params.year_min,
            year_max: params.year_max,
            tag: params.tag,
            collection_id: params.collection_id,
            starred: params.starred,
        })
        .await?;
    Ok(Json(LibraryPageDTO {
        items: page.items.into_iter().map(to_item_dto).collect(),
        next_cursor: page.next_cursor,
        has_more: page.has_more,
        total_count: page.total_count,
    }))
}

/// POST /items
pub async fn post_items(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<ItemInputDTO>,
) -> Result<impl IntoResponse, ApiError> {
    if dto.title.trim().is_empty() {
        return Err(ApiError::BadRequest("title cannot be empty".to_string()));
    }
    let item = svc.create_item(to_item_input(dto)?).await?;
    Ok((StatusCode::CREATED, Json(to_item_dto(item))))
}

/// GET /items/{id}
pub async fn get_item(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<ItemDTO>, ApiError> {
    let item = svc
        .get_item(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("item {id}")))?;
    Ok(Json(to_item_dto(item)))
}

/// PUT /items/{id}
pub async fn put_item(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    headers: axum::http::HeaderMap,
    Json(dto): Json<ItemInputDTO>,
) -> Result<Json<ItemDTO>, ApiError> {
    let if_match = headers
        .get(axum::http::header::IF_MATCH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim_matches('"').parse::<i64>().ok());
    let expected_version = dto.expected_version.or(if_match);
    let item = svc
        .update_item_versioned(id, to_item_input(dto)?, expected_version)
        .await?;
    Ok(Json(to_item_dto(item)))
}

/// DELETE /items/{id}
pub async fn delete_item(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_item(id).await? {
        return Err(ApiError::NotFound(format!("item {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// GET /trash
pub async fn get_trash(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<Vec<ItemDTO>>, ApiError> {
    let items = svc.list_trashed_items().await?;
    Ok(Json(items.into_iter().map(to_item_dto).collect()))
}

/// POST /items/{id}/trash
pub async fn post_item_trash(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.trash_item(id).await? {
        return Err(ApiError::NotFound(format!("active item {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// POST /items/{id}/restore
pub async fn post_item_restore(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.restore_item(id).await? {
        return Err(ApiError::NotFound(format!("trashed item {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// GET /items/{id}/metadata
pub async fn get_item_metadata(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<CanonicalMetadata>, ApiError> {
    Ok(Json(svc.get_item_metadata(id).await?))
}

/// PUT /items/{id}/metadata
pub async fn put_item_metadata(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    headers: axum::http::HeaderMap,
    Query(params): Query<MetadataUpdateParams>,
    Json(payload): Json<MetadataUpdatePayload>,
) -> Result<Json<MetadataUpdateResponseDTO>, ApiError> {
    let (meta, body_expected_version) = match payload {
        MetadataUpdatePayload::Wrapped {
            metadata,
            expected_version,
        } => (metadata, expected_version),
        MetadataUpdatePayload::Direct(metadata) => (metadata, None),
    };

    let if_match = headers
        .get(axum::http::header::IF_MATCH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim_matches('"').parse::<i64>().ok());

    let expected_version = body_expected_version
        .or(params.expected_version)
        .or(if_match);

    let (item, updated_meta) = svc
        .update_item_metadata(id, &meta, expected_version)
        .await?;
    Ok(Json(MetadataUpdateResponseDTO {
        item: to_item_dto(item),
        metadata: updated_meta,
    }))
}
