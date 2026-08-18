use axum::extract::{Path, Query, State};
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

#[derive(serde::Deserialize, Default)]
pub struct DuplicateReviewParams {
    pub status: Option<String>,
    pub limit: Option<usize>,
}

#[derive(serde::Deserialize, Default)]
pub struct DuplicateReviewPreviewBody {
    pub limit: Option<usize>,
}

/// POST /dedup/reviews/preview
pub async fn post_dedup_reviews_preview(
    State(svc): State<Arc<dyn Service>>,
    body: Option<Json<DuplicateReviewPreviewBody>>,
) -> Result<Json<DuplicateReviewListResponseDTO>, ApiError> {
    let limit = body.and_then(|b| b.limit).unwrap_or(50);
    let reviews = svc.preview_duplicate_reviews(limit).await?;
    let reviews = reviews
        .into_iter()
        .map(|review| serde_json::to_value(review).map_err(|e| ApiError::Internal(e.to_string())))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(DuplicateReviewListResponseDTO { reviews }))
}

/// GET /dedup/reviews
pub async fn get_dedup_reviews(
    State(svc): State<Arc<dyn Service>>,
    Query(params): Query<DuplicateReviewParams>,
) -> Result<Json<DuplicateReviewListResponseDTO>, ApiError> {
    let limit = params.limit.unwrap_or(100);
    let reviews = svc
        .list_duplicate_reviews(params.status.as_deref(), limit)
        .await?;
    let reviews = reviews
        .into_iter()
        .map(|review| serde_json::to_value(review).map_err(|e| ApiError::Internal(e.to_string())))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(DuplicateReviewListResponseDTO { reviews }))
}

/// GET /dedup/reviews/{id}
pub async fn get_dedup_review(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<DuplicateReview>, ApiError> {
    let review = svc
        .get_duplicate_review(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("duplicate review {id}")))?;
    Ok(Json(review))
}

/// POST /dedup/reviews/{id}/resolve
pub async fn post_dedup_review_resolve(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
    Json(mut req): Json<DuplicateResolutionRequest>,
) -> Result<Json<DuplicateResolutionResult>, ApiError> {
    req.review_id = id;
    let res = svc.resolve_duplicate_review(req).await?;
    Ok(Json(res))
}

/// GET /dedup/candidates
pub async fn get_dedup_candidates(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<Vec<DedupCandidateDTO>>, ApiError> {
    let candidates = svc.find_duplicates().await?;
    let dtos = candidates
        .into_iter()
        .map(|c| DedupCandidateDTO {
            primary_item: to_item_dto(c.primary_item),
            duplicate_item: to_item_dto(c.duplicate_item),
            match_reason: c.match_reason,
        })
        .collect();
    Ok(Json(dtos))
}

/// POST /dedup/merge
pub async fn post_dedup_merge(
    State(svc): State<Arc<dyn Service>>,
    Json(dto): Json<MergeRequestDTO>,
) -> Result<Json<ItemDTO>, ApiError> {
    if dto.primary_item_id <= 0 || dto.duplicate_item_id <= 0 {
        return Err(ApiError::BadRequest(
            "valid primary_item_id and duplicate_item_id required".to_string(),
        ));
    }
    let res = svc
        .merge_items(dto.primary_item_id, dto.duplicate_item_id)
        .await?;
    Ok(Json(to_item_dto(res)))
}

/// POST /dedup/auto
pub async fn post_dedup_auto(
    State(svc): State<Arc<dyn Service>>,
) -> Result<Json<DedupResultDTO>, ApiError> {
    let res = svc.run_auto_dedup().await?;
    Ok(Json(DedupResultDTO {
        merged_count: res.merged_count as i64,
        merged_ids: res.merged_ids,
    }))
}
