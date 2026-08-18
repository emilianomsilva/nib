use axum::extract::{Path, State};
use axum::Json;
use std::sync::Arc;
use toth_app::Service;

use crate::dto::*;
use crate::error::ApiError;

/// GET /jobs
pub async fn get_jobs(State(svc): State<Arc<dyn Service>>) -> Result<Json<Vec<JobDTO>>, ApiError> {
    let list = svc.list_jobs().await?;
    let dtos = list.into_iter().map(to_job_dto).collect();
    Ok(Json(dtos))
}

/// GET /jobs/{id}
pub async fn get_job(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<JobDTO>, ApiError> {
    let job = svc
        .get_job(id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("job {id}")))?;
    Ok(Json(to_job_dto(job)))
}

/// POST /jobs/{id}/retry
pub async fn post_job_retry(
    State(svc): State<Arc<dyn Service>>,
    Path(id): Path<i64>,
) -> Result<Json<JobDTO>, ApiError> {
    let job = svc.retry_job(id).await?;
    Ok(Json(to_job_dto(job)))
}
