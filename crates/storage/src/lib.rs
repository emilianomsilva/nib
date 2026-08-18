//! Deterministic SQLite repository, schema migrations, and FTS5 BM25 search for Toth.

pub mod attachments;
pub mod db;
pub mod enrichment;
pub mod error;
pub mod file_review;
pub mod ingest;
pub mod jobs;
pub mod library_query;
pub mod lock;
pub mod migrations;
pub mod models;
pub mod purge;
pub mod repository;

pub use db::Database;
pub use error::{validate_sha256, StorageError};
pub use lock::ProcessLock;
pub use migrations::{migrate, Migration, MIGRATIONS};
pub use models::*;
pub use repository::{StorageReader, StorageRepository};
