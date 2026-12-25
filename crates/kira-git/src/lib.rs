//! Git through the `git` the user has installed, and GitHub through their
//! `gh`.
//!
//! Nothing here discards work: removing a worktree that holds changes needs an
//! explicit confirmation, restoring files saves them first, and there is no
//! reset, clean or forced push. Pull requests are merged only on GitHub, when
//! the user asks.

#![warn(missing_docs)]

mod branch;
mod commit;
mod diff;
mod error;
mod github;
mod github_account;
mod github_actions;
mod github_feedback;
mod github_news;
mod github_profile;
mod github_runs;
mod issue_work;
mod overlap;
mod project;
mod pull_request_work;
mod restore;
mod run;
mod search;
mod status;
mod tools;
mod worktree;

use std::path::{Component, Path, PathBuf};

pub use branch::Branch;
pub use commit::Selection;
pub use diff::Diff;
pub use error::{Error, Result};
pub use github::{
    Check, CheckResult, Comment, Filter, GitHub, Issue, IssueDetail, ItemState, Label, PullRequest,
    PullRequestDetail,
};
pub use github_account::{GitHubAccount, RemoteRepository};
pub use github_actions::{ItemKind, MergeMethod, NewPullRequest};
pub use github_feedback::{FailedCheck, Feedback, FeedbackComment, ReviewThread};
pub use github_news::{FinishedChecks, News, Seen};
pub use github_profile::{ContributionDay, Contributions, Profile};
pub use github_runs::{Job, Log, Rerun, RunDetail, RunState, Step, WorkflowRun};
pub use issue_work::{IssueWork, branch_name, first_message};
pub use project::{NewRepository, UploadPreview, Visibility, create_project_folder};
pub use restore::PendingRestore;
pub use search::search_files;
pub use status::{ChangeKind, FileChange, Status};
pub use tools::{GhState, Tools, tools};
pub use worktree::{Removal, Worktree};

use crate::run::Run;

/// A working tree: the project folder or one of its worktrees.
#[derive(Clone, Debug)]
pub struct Repository {
    root: PathBuf,
}

impl Repository {
    /// Opens the working tree that contains `dir`.
    ///
    /// # Errors
    ///
    /// Fails if git is not installed or `dir` is not inside a working tree.
    pub async fn open(dir: &Path) -> Result<Self> {
        let output = Run::git(dir, ["rev-parse", "--show-toplevel"])
            .output()
            .await?;
        if !output.success {
            return Err(Error::NotARepository(dir.to_path_buf()));
        }
        Ok(Self {
            root: PathBuf::from(output.line()),
        })
    }

    /// Top folder of the working tree.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether there is at least one commit.
    async fn has_commits(&self) -> Result<bool> {
        let args = ["rev-parse", "--verify", "--quiet", "HEAD"];
        Ok(Run::git(&self.root, args).output().await?.success)
    }
}

/// Rejects paths that could point outside the working tree.
fn check_path(path: &str) -> Result<()> {
    let inside = Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if path.is_empty() || !inside {
        return Err(Error::InvalidPath(path.to_owned()));
    }
    Ok(())
}
