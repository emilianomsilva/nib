use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;
use toth_app::{Pagination, SearchFilter, SearchQuery as AppSearchQuery, SearchScope, Service};

use crate::dto::*;
use crate::error::ApiError;

fn parse_scope(scope: Option<&str>) -> SearchScope {
    match scope.unwrap_or("both").to_ascii_lowercase().as_str() {
        "items" => SearchScope::Items,
        "chunks" => SearchScope::Chunks,
        _ => SearchScope::Both,
    }
}

fn to_app_query(dto: SearchQueryDTO) -> AppSearchQuery {
    let nested_filter = dto.filter.unwrap_or_default();
    let page = dto.page;
    AppSearchQuery {
        query: dto.query,
        scope: parse_scope(dto.scope.as_deref()),
        filter: SearchFilter {
            collection_id: nested_filter.collection_id.or(dto.collection_id),
            tag: nested_filter.tag.or(dto.tag),
            document_type: nested_filter.document_type.or(dto.document_type),
            starred: nested_filter.starred.or(dto.starred),
            author: nested_filter.author.or(dto.authors),
            year_min: nested_filter.year_min.or(dto.year_min),
            year_max: nested_filter.year_max.or(dto.year_max),
        },
        page: Pagination {
            limit: dto
                .limit
                .or_else(|| page.as_ref().map(|value| value.limit))
                .unwrap_or(50),
            offset: dto
                .offset
                .or_else(|| page.as_ref().map(|value| value.offset))
                .unwrap_or(0),
        },
    }
}

fn to_search_query_dto(query: toth_app::SearchQuery) -> SearchQueryDTO {
    let author = query.filter.author.clone();
    let year_min = query.filter.year_min;
    let year_max = query.filter.year_max;
    let document_type = query.filter.document_type.clone();
    let tag = query.filter.tag.clone();
    let collection_id = query.filter.collection_id;
    let starred = query.filter.starred;
    SearchQueryDTO {
        query: query.query,
        scope: Some(match query.scope {
            SearchScope::Items => "items".to_string(),
            SearchScope::Chunks => "chunks".to_string(),
            SearchScope::Both => "both".to_string(),
        }),
        filter: Some(SearchFilterDTO {
            collection_id,
            tag: tag.clone(),
            document_type: document_type.clone(),
            starred,
            author: author.clone(),
            year_min,
            year_max,
        }),
        page: Some(SearchPageDTO {
            limit: query.page.limit,
            offset: query.page.offset,
        }),
        limit: Some(query.page.limit),
        offset: Some(query.page.offset),
        authors: author,
        year_min,
        year_max,
        document_type,
        tag,
        collection_id,
        starred,
    }
}

/// POST /search
pub async fn post_search(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<SearchQueryDTO>,
) -> Result<Json<toth_app::SearchResult>, ApiError> {
    let resp = svc.search(to_app_query(dto)).await?;
    Ok(Json(resp))
}

/// POST /search/rebuild
pub async fn post_search_rebuild(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    svc.rebuild_fts().await?;
    Ok(Json(serde_json::json!({
        "status": "ok",
        "message": "derived metadata index rebuilt successfully"
    })))
}

/// POST /search/reindex
pub async fn post_search_reindex(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    svc.rebuild_fts().await?;
    Ok(Json(serde_json::json!({
        "status": "ok",
        "message": "reindexed all items"
    })))
}

fn to_saved_search_dto(saved: SavedSearch) -> SavedSearchDTO {
    SavedSearchDTO {
        id: saved.id,
        name: saved.name,
        query: to_search_query_dto(saved.query),
        created_at: saved.created_at,
        updated_at: saved.updated_at,
    }
}

/// GET /saved-searches
pub async fn get_saved_searches(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<Vec<SavedSearchDTO>>, ApiError> {
    Ok(Json(
        svc.list_saved_searches()
            .await?
            .into_iter()
            .map(to_saved_search_dto)
            .collect(),
    ))
}

/// POST /saved-searches
pub async fn post_saved_searches(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<SavedSearchInputDTO>,
) -> Result<impl IntoResponse, ApiError> {
    if dto.name.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "saved search name cannot be empty".to_string(),
        ));
    }
    let saved = svc
        .create_saved_search(&dto.name, to_app_query(dto.query))
        .await?;
    Ok((StatusCode::CREATED, Json(to_saved_search_dto(saved))))
}

/// DELETE /saved-searches/{id}
pub async fn delete_saved_search(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if !svc.delete_saved_search(id).await? {
        return Err(ApiError::NotFound(format!("saved search {id}")));
    }
    Ok(StatusCode::NO_CONTENT)
}
