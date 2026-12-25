//! Working on the branch of a pull request, in a folder of its own.

use std::{ffi::OsStr, path::Path};

use crate::{Error, GitHub, ItemState, PullRequest, Repository, Result, Worktree, run::Run};

impl GitHub {
    /// Reads a pull request to work on its branch.
    ///
    /// # Errors
    ///
    /// [`Error::PullRequestClosed`] if it is not open. Fails like
    /// [`pull_request`](Self::pull_request) otherwise.
    pub async fn pull_request_work(&self, number: u64) -> Result<PullRequest> {
        let found = self.pull_request(number).await?.pull_request;
        if found.issue.state != ItemState::Open {
            return Err(Error::PullRequestClosed(number));
        }
        Ok(found)
    }
}

impl Repository {
    /// The worktree that has `branch` checked out, the main folder included.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read the repository.
    pub async fn worktree_of(&self, branch: &str) -> Result<Option<Worktree>> {
        let trees = self.worktrees().await?;
        // Git still lists the ones whose folder was deleted by hand.
        Ok(trees
            .into_iter()
            .find(|tree| tree.branch.as_deref() == Some(branch) && tree.path.is_dir()))
    }

    /// Fetches `origin` and creates a worktree in `path` on `branch`, at `commit` or, if the
    /// local branch already has it, at what was committed after it. The branch tracks the one of
    /// `origin`, so a push goes to the pull request.
    ///
    /// # Errors
    ///
    /// [`Error::NotInOrigin`] if the branch of `origin` is missing or at another commit, as with
    /// the pull request of a fork, and [`Error::Diverged`] if the local branch has commits of its
    /// own and lacks others. Nothing is created then. Fails if `origin` cannot be fetched, the
    /// folder is not empty or another worktree has the branch.
    pub async fn add_branch_worktree(
        &self,
        path: &Path,
        branch: &str,
        commit: &str,
    ) -> Result<Repository> {
        self.check_branch_name(branch).await?;
        self.fetch_branches().await?;
        let local = format!("refs/heads/{branch}");
        let remote = format!("refs/remotes/origin/{branch}");
        // Another branch may have the same name, so the commit tells it is the right one.
        if self.commit_of(&remote).await?.as_deref() != Some(commit) {
            return Err(Error::NotInOrigin(branch.to_owned()));
        }
        let exists = self.commit_of(&local).await?.is_some();
        let behind = exists && self.is_ancestor(&local, &remote).await?;
        if exists && !behind && !self.is_ancestor(&remote, &local).await? {
            return Err(Error::Diverged(branch.to_owned()));
        }

        let mut args: Vec<&OsStr> = vec!["worktree".as_ref(), "add".as_ref()];
        if exists {
            args.extend::<[&OsStr; 3]>(["--".as_ref(), path.as_os_str(), branch.as_ref()]);
        } else {
            args.extend::<[&OsStr; 6]>([
                "--track".as_ref(),
                "-b".as_ref(),
                branch.as_ref(),
                "--".as_ref(),
                path.as_os_str(),
                remote.as_ref(),
            ]);
        }
        Run::git(&self.root, args).run().await?;
        let tree = Repository::open(path).await?;
        if behind {
            let args = ["merge", "--ff-only", "--quiet", commit];
            Run::git(&tree.root, args).run().await?;
        }
        Ok(tree)
    }

    /// The commit a reference points to, if it exists.
    async fn commit_of(&self, reference: &str) -> Result<Option<String>> {
        let args = ["rev-parse", "--verify", "--quiet", reference];
        let output = Run::git(&self.root, args).output().await?;
        Ok(output.success.then(|| output.line()))
    }

    /// Whether `newer` contains every commit of `older`.
    async fn is_ancestor(&self, older: &str, newer: &str) -> Result<bool> {
        let args = ["merge-base", "--is-ancestor", older, newer];
        let output = Run::git(&self.root, args).output().await?;
        match output.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(output.error()),
        }
    }
}
