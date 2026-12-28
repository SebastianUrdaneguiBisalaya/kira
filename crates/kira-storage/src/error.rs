//! Storage errors.

use std::path::PathBuf;

/// Result of a storage operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why a storage operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// SQLite reported a failure.
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    /// A file of the database could not be read.
    #[error("cannot read the database file: {0}")]
    Io(#[from] std::io::Error),

    /// The project or session does not exist.
    #[error("not found")]
    NotFound,

    /// Paths are stored as text, so they must be valid UTF-8.
    #[error("path is not valid UTF-8: {}", .0.display())]
    InvalidPath(PathBuf),

    /// Writing to a database from a newer version could corrupt it.
    #[error("the database was created by a newer version of Kira")]
    NewerDatabase,

    /// The operation was cancelled before it finished.
    #[error("the database operation was interrupted")]
    Interrupted,
}
