//! Error types for the SQLite storage layer.

use thiserror::Error;

/// Errors returned by `Storage` operations.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Record not found: {0}")]
    NotFound(String),
    #[error("Invalid stored integer conversion for '{0}'")]
    InvalidInteger(&'static str),
}
