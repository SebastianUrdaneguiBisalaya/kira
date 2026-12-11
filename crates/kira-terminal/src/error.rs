//! Terminal errors.

use std::path::PathBuf;

/// Result of a terminal operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why a terminal operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The folder to start in does not exist.
    #[error("`{0}` is not a folder")]
    NotADirectory(PathBuf),

    /// The system could not create or control the terminal.
    #[error("terminal error: {0}")]
    Pty(String),

    /// The program in the terminal is gone.
    #[error("the terminal is closed")]
    Closed,

    /// A background task ended unexpectedly.
    #[error("the operation was interrupted")]
    Interrupted,

    /// A thread could not be started.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Error {
    /// The PTY library's errors have no type of their own to wrap.
    pub(crate) fn pty(error: impl std::fmt::Display) -> Self {
        Self::Pty(error.to_string())
    }
}
