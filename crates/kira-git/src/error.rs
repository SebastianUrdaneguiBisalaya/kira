//! Git and GitHub errors.

use std::path::PathBuf;

/// Result of a git or GitHub operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why a git or GitHub operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// There is no `git` or `gh` to run.
    #[error("`{0}` is not installed")]
    NotInstalled(&'static str),

    /// `gh` has no account to use.
    #[error("GitHub CLI is not signed in: run `gh auth login` in a terminal")]
    NotSignedIn,

    /// Not usable as a folder or repository name.
    #[error("`{0}` is not a valid name")]
    InvalidName(String),

    /// A deletion was not confirmed with the repository's name.
    #[error("type `{0}` to confirm")]
    NameMismatch(String),

    /// Connecting would replace the existing `origin`.
    #[error("the project already has a remote called `origin`")]
    RemoteExists,

    /// A title or comment was empty.
    #[error("the text cannot be empty")]
    EmptyText,

    /// A merge was requested without the id of the reviewed commit.
    #[error("`{0}` is not a commit id")]
    InvalidCommit(String),

    /// `gh` answered something unreadable.
    #[error("could not read the response from gh: {0}")]
    Response(String),

    /// The folder is not under version control.
    #[error("`{0}` is not a git repository")]
    NotARepository(PathBuf),

    /// `git` or `gh` refused. The message is its own.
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

    /// A branch for the issue already exists; it is never overwritten.
    #[error("the branch `{0}` already exists")]
    BranchExists(String),

    /// Work can only start on an open issue.
    #[error("issue #{0} is not open")]
    IssueClosed(u64),

    /// Work can only start on an open pull request.
    #[error("pull request #{0} is not open")]
    PullRequestClosed(u64),

    /// The branch of a pull request is not the one in `origin`: it is in a fork, or `origin` has
    /// another commit.
    #[error("the branch `{0}` of the pull request is not in `origin`, it may be in a fork")]
    NotInOrigin(String),

    /// The local branch and the one of `origin` each have commits the other lacks.
    #[error("the local branch `{0}` and the one in `origin` have different commits")]
    Diverged(String),

    /// The command took too long and was terminated.
    #[error("the command took too long")]
    Timeout,

    /// The command could not be run.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
