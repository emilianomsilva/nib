use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("json serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("migration error on version {version}: {message}")]
    Migration { version: usize, message: String },

    #[error(
        "migration checksum mismatch on version {version}: expected {expected}, found {found}"
    )]
    ChecksumMismatch {
        version: usize,
        expected: String,
        found: String,
    },

    #[error("process lock error: {0}")]
    Lock(String),

    #[error("record not found: {0}")]
    NotFound(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("item {item_id} version conflict: expected {expected}, current {current}")]
    VersionConflict {
        item_id: i64,
        expected: i64,
        current: i64,
    },

    #[error("invalid SHA-256 hash format: {0}")]
    InvalidHash(String),

    #[error("invalid query: {0}")]
    InvalidQuery(String),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("validation error: {0}")]
    Validation(String),
}

/// Validate if string is a valid 64-character lowercase/uppercase hex SHA-256 string.
pub fn validate_sha256(hash: &str) -> Result<(), StorageError> {
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(StorageError::InvalidHash(hash.to_string()));
    }
    Ok(())
}
