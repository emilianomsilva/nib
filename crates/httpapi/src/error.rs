use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use thiserror::Error;
use toth_app::AppError;

use crate::dto::ErrorResponse;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("{0}")]
    App(#[from] AppError),

    #[error("bad request: {0}")]
    BadRequest(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("payload too large: {0}")]
    PayloadTooLarge(String),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("unprocessable: {0}")]
    Unprocessable(String),

    #[error("internal server error: {0}")]
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            ApiError::BadRequest(msg) => (StatusCode::BAD_REQUEST, "INVALID_INPUT", msg),
            ApiError::NotFound(msg) => (StatusCode::NOT_FOUND, "NOT_FOUND", msg),
            ApiError::PayloadTooLarge(msg) => {
                (StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", msg)
            }
            ApiError::Conflict(msg) => (StatusCode::CONFLICT, "VERSION_CONFLICT", msg),
            ApiError::Unprocessable(msg) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "UNPROCESSABLE", msg)
            }
            ApiError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", msg),
            ApiError::App(app_err) => match app_err {
                AppError::NotFound(msg) => (StatusCode::NOT_FOUND, "NOT_FOUND", msg),
                AppError::InvalidInput(msg) => (StatusCode::BAD_REQUEST, "INVALID_INPUT", msg),
                AppError::PayloadTooLarge(msg) => {
                    (StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE", msg)
                }
                AppError::AlreadyExists(msg) => (StatusCode::CONFLICT, "ALREADY_EXISTS", msg),
                AppError::Conflict(msg) => (StatusCode::CONFLICT, "VERSION_CONFLICT", msg),
                AppError::ConfirmationRequired => (
                    StatusCode::BAD_REQUEST,
                    "CONFIRMATION_REQUIRED",
                    "explicit confirmation is required".to_string(),
                ),
                AppError::PathConflict(msg) => (StatusCode::CONFLICT, "PATH_CONFLICT", msg),
                AppError::FileChanged(msg) => (StatusCode::CONFLICT, "FILE_CHANGED", msg),
                AppError::SearchIndexRebuilding => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "SEARCH_INDEX_REBUILDING",
                    "search index is rebuilding; retry shortly".to_string(),
                ),
                AppError::RecoveryRequired(msg) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, "RECOVERY_REQUIRED", msg)
                }
                other => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    other.to_string(),
                ),
            },
        };

        let body = ErrorResponse {
            error: message.clone(),
            code: code.to_string(),
            message,
            errors: Vec::new(),
        };

        (status, Json(body)).into_response()
    }
}
