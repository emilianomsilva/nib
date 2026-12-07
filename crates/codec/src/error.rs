use thiserror::Error;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("unsupported document format: {0}")]
    UnsupportedFormat(String),

    #[error("syntax error in {format}: {message}")]
    SyntaxError {
        format: &'static str,
        message: String,
    },

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("empty document: no records found")]
    EmptyDocument,
}
