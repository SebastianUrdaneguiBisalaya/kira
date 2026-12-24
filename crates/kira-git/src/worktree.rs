//! Worktrees: extra folders of the same repository, one per parallel task.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Error, Repository, Result, run::Run};

/// A working tree of the repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    /// Its folder.
    pub path: PathBuf,
    /// Checked out branch, if not detached.
    pub branch: Option<String>,
    /// The original folder, which cannot be removed.
    pub main: bool,
}

/// How careful to be when removing a worktree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Removal {
    /// Refuse if anything would be lost.
    Safe,
    /// The user confirmed that uncommitted work can be deleted.
    DiscardChanges,
}

impl Repository {
    /// All worktrees, the main one first.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read the repository.
    pub async fn worktrees(&self) -> Result<Vec<Worktree>> {
        let args = ["worktree", "list", "--porcelain", "-z"];
        let output = Run::git(&self.root, args).run().await?;
        Ok(parse(&output.stdout))
    }

    /// Creates a worktree in `path` on a new branch starting at the current
    /// commit.
    ///
    /// # Errors
    ///
    /// Fails if the branch name is invalid or taken, the folder is not empty,
    /// or the repository has no commits.
    pub async fn add_worktree(&self, path: &Path, branch: &str) -> Result<Repository> {
        self.check_branch_name(branch).await?;
        let args: [&OsStr; 6] = [
            "worktree".as_ref(),
            "add".as_ref(),
            "-b".as_ref(),
            branch.as_ref(),
            "--".as_ref(),
            path.as_os_str(),
        ];
        Run::git(&self.root, args).run().await?;
        Repository::open(path).await
    }

    /// Deletes a worktree's folder. Its branch and commits are kept. Files
    /// ignored by git, such as build output, are deleted with it.
    ///
    /// # Errors
    ///
    /// With [`Removal::Safe`], [`Error::UncommittedChanges`] or
    /// [`Error::UnreferencedCommits`] if work would be lost. Always fails for
    /// the main folder or a folder that is not a worktree.
    pub async fn remove_worktree(&self, path: &Path, removal: Removal) -> Result<()> {
        let worktree = self.linked_worktree(path).await?;
        if removal == Removal::Safe {
            loses_nothing(&worktree).await?;
        }

        let mut args: Vec<&OsStr> = vec!["worktree".as_ref(), "remove".as_ref()];
        if removal == Removal::DiscardChanges {
            args.push("--force".as_ref());
        }
        args.extend::<[&OsStr; 2]>(["--".as_ref(), worktree.path.as_os_str()]);
        Run::git(&self.root, args).run().await?;
        Ok(())
    }

    /// Checks that removing a worktree loses no work, without removing it.
    ///
    /// # Errors
    ///
    /// The ones [`remove_worktree`](Self::remove_worktree) gives with
    /// [`Removal::Safe`].
    pub async fn check_worktree_removal(&self, path: &Path) -> Result<()> {
        loses_nothing(&self.linked_worktree(path).await?).await
    }

    /// The worktree at `path`, which is not the main folder.
    async fn linked_worktree(&self, path: &Path) -> Result<Worktree> {
        let unknown = || Error::UnknownWorktree(path.to_path_buf());
        let wanted = path.canonicalize().map_err(|_| unknown())?;
        self.worktrees()
            .await?
            .into_iter()
            .find(|tree| tree.path.canonicalize().is_ok_and(|found| found == wanted))
            .filter(|tree| !tree.main)
            .ok_or_else(unknown)
    }

    /// Some branch or tag contains the checked out commit.
    async fn head_is_referenced(&self) -> Result<bool> {
        let args = ["for-each-ref", "--count=1", "--contains=HEAD"];
        Ok(!Run::git(&self.root, args).run().await?.stdout.is_empty())
    }
}

/// Fails if the worktree holds changes or commits that exist nowhere else.
async fn loses_nothing(worktree: &Worktree) -> Result<()> {
    let tree = Repository::open(&worktree.path).await?;
    if !tree.status().await?.changes.is_empty() {
        return Err(Error::UncommittedChanges);
    }
    if worktree.branch.is_none() && !tree.head_is_referenced().await? {
        return Err(Error::UnreferencedCommits);
    }
    Ok(())
}

/// Parses `worktree list --porcelain -z`: attributes end with NUL and an
/// empty record separates worktrees.
fn parse(bytes: &[u8]) -> Vec<Worktree> {
    let mut worktrees: Vec<Worktree> = Vec::new();
    for record in bytes.split(|&byte| byte == 0) {
        let record = String::from_utf8_lossy(record);
        if let Some(path) = record.strip_prefix("worktree ") {
            worktrees.push(Worktree {
                path: PathBuf::from(path),
                branch: None,
                main: worktrees.is_empty(),
            });
        } else if let Some(branch) = record.strip_prefix("branch refs/heads/")
            && let Some(worktree) = worktrees.last_mut()
        {
            worktree.branch = Some(branch.to_owned());
        }
    }
    worktrees
}
