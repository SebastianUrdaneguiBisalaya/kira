//! Local branches.

use serde::{Deserialize, Serialize};

use crate::{Error, Repository, Result, run::Run};

/// Most branches listed, the recently used ones first.
const MAX_BRANCHES: usize = 200;

/// A local branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Branch {
    /// Its name.
    pub name: String,
    /// It is checked out in this working tree.
    pub current: bool,
}

impl Repository {
    /// Local branches, most recently committed first.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read the repository.
    pub async fn branches(&self) -> Result<Vec<Branch>> {
        let count = format!("--count={MAX_BRANCHES}");
        let args = [
            "for-each-ref",
            "--sort=-committerdate",
            &count,
            "--format=%(HEAD)%(refname:lstrip=2)",
            "refs/heads",
        ];
        let output = Run::git(&self.root, args).run().await?;
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut name = line.chars();
                let head = name.next()?;
                Some(Branch {
                    name: name.as_str().to_owned(),
                    current: head == '*',
                })
            })
            .collect())
    }

    /// The branch checked out in this working tree, `None` with a detached `HEAD`. Much
    /// cheaper than [`status`](Self::status), which also reads the changes.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read the repository.
    pub async fn checked_out_branch(&self) -> Result<Option<String>> {
        let output = Run::git(&self.root, ["branch", "--show-current"])
            .run()
            .await?;
        let name = output.line();
        Ok((!name.is_empty()).then_some(name))
    }

    /// Creates a branch from the current commit and switches to it, keeping
    /// uncommitted changes.
    ///
    /// # Errors
    ///
    /// Fails if the name is invalid or already taken.
    pub async fn create_branch(&self, name: &str) -> Result<()> {
        self.check_branch_name(name).await?;
        Run::git(&self.root, ["switch", "--create", name])
            .run()
            .await?;
        Ok(())
    }

    /// Deletes a branch whose commits are all in the current one, so nothing is lost.
    ///
    /// # Errors
    ///
    /// Fails if it has commits of its own, is checked out somewhere or does not exist.
    pub async fn delete_merged_branch(&self, name: &str) -> Result<()> {
        Run::git(&self.root, ["branch", "--delete", "--", name])
            .run()
            .await?;
        Ok(())
    }

    pub(crate) async fn check_branch_name(&self, name: &str) -> Result<()> {
        let invalid = || Error::InvalidBranchName(name.to_owned());
        // A leading dash would be read as an option.
        if name.starts_with('-') {
            return Err(invalid());
        }
        let reference = format!("refs/heads/{name}");
        let args = ["check-ref-format", &reference];
        if Run::git(&self.root, args).output().await?.success {
            Ok(())
        } else {
            Err(invalid())
        }
    }
}
