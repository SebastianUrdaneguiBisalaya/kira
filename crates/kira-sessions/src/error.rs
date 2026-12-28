//! Session manager errors.

use kira_core::ProviderId;

/// Result of a session operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why a session operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The agent failed.
    #[error(transparent)]
    Agent(#[from] kira_core::Error),

    /// The history could not be read or written.
    #[error(transparent)]
    Storage(#[from] kira_storage::Error),

    /// The session's files could not be saved or restored.
    #[error(transparent)]
    Git(#[from] kira_git::Error),

    /// No driver handles this provider.
    #[error("unknown provider `{0}`")]
    UnknownProvider(ProviderId),

    /// A guest is another provider's agent.
    #[error("the session already works with this agent")]
    OwnAgent,

    /// The guest agent reported a failure.
    #[error("{0}")]
    Guest(String),

    /// The session's agent cannot give tasks to others.
    #[error("this agent cannot give tasks to other agents")]
    NoTools,

    /// The agent gave a task without saying what to do.
    #[error("the task is empty")]
    EmptyTask,

    /// A task that only reads ended without a word, also when asked again.
    #[error("the agent ended without writing a result")]
    NoResult,

    /// The session has no such task, or it was forgotten.
    #[error("there is no task with that number")]
    UnknownTask,

    /// As many tasks as one session can have are working.
    #[error("too many tasks are working; wait until one ends")]
    TooManyTasks,

    /// Another task already changes files in the folder of the session.
    #[error("this folder is not a git repository, so only one task can change its files at a time")]
    FolderTaken,

    /// The agent wants to change files while it plans.
    #[error("in plan mode tasks can only read")]
    OnlyReads,

    /// The provider offers no model to use.
    #[error("the agent has no model")]
    NoModel,

    /// No text file of the session changed.
    #[error("there are no changes to review")]
    NothingToReview,

    /// The reviewer did not answer in the form it was asked for.
    #[error("the review could not be read")]
    UnreadableReview,

    /// Settings and files cannot change in the middle of a turn.
    #[error("the session is busy; stop it first")]
    Busy,

    /// The folder is not a worktree Kira created, or a session uses it.
    #[error("the folder is not an unused worktree")]
    NotLeftover,

    /// No session can start while the app is quitting.
    #[error("Kira is quitting")]
    ShuttingDown,

    /// A background task ended unexpectedly.
    #[error("the operation was interrupted")]
    Interrupted,
}
