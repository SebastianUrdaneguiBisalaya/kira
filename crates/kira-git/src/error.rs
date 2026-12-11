//! Git errors.

use std::path::PathBuf;

/// Result of a git operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why a git operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// There is no `git` to run.
    #[error("git is not installed")]
    NotInstalled,

    /// The folder is not under version control.
    #[error("`{0}` is not a git repository")]
    NotARepository(PathBuf),

    /// Git refused. The message is its own.
    #[error("{0}")]
    Failed(String),

    /// The path is not inside the working tree.
    #[error("`{0}` is not a path inside the repository")]
    InvalidPath(String),

    /// Git does not accept this branch name.
    #[error("`{0}` is not a valid branch name")]
    InvalidBranchName(String),

    /// A commit was requested without files or without changes.
    #[error("there is nothing to commit")]
    NothingToCommit,

    /// The folder is not a removable worktree of this repository.
    #[error("`{0}` is not a worktree of this repository")]
    UnknownWorktree(PathBuf),

    /// Removing the worktree would lose changes that were never committed.
    #[error("the worktree has uncommitted changes")]
    UncommittedChanges,

    /// Removing the worktree would lose commits that are on no branch.
    #[error("the worktree has commits that are not on any branch")]
    UnreferencedCommits,

    /// Git took too long and was terminated.
    #[error("git took too long")]
    Timeout,

    /// Git could not be run.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
