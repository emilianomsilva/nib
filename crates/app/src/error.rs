use std::path::PathBuf;
use thiserror::Error;

/// Domain errors returned by the Toth application service.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("resource not found: {0}")]
    NotFound(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("payload too large: {0}")]
    PayloadTooLarge(String),

    #[error("search index is rebuilding")]
    SearchIndexRebuilding,

    #[error("resource already exists: {0}")]
    AlreadyExists(String),

    #[error("resource version conflict: {0}")]
    Conflict(String),

    #[error("explicit confirmation is required")]
    ConfirmationRequired,

    #[error("destination path already exists: {0}")]
    PathConflict(String),

    #[error("external file changed since preview: {0}")]
    FileChanged(String),

    #[error("managed file cannot be renamed externally: {0}")]
    ManagedFile(String),

    #[error("filesystem recovery is required: {0}")]
    RecoveryRequired(String),

    #[error("storage error: {0}")]
    Storage(#[from] toth_storage::StorageError),

    #[error("ETL error: {0}")]
    Etl(#[from] toth_etl::EtlError),

    #[error("codec error: {0}")]
    Codec(#[from] toth_codec::CodecError),

    #[error("enrichment error: {0}")]
    Enrich(#[from] toth_enrich::EnrichError),

    #[error("I/O error at {path:?}: {source}")]
    IoWithPath {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("database query error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("{0}")]
    Other(String),
}
