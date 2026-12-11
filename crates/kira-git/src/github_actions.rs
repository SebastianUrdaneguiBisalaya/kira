//! Changes on GitHub, each one made because the user asked for it.
//!
//! Nothing here runs by itself, bypasses branch protections or is offered to
//! agents.

use serde::{Deserialize, Serialize};

use crate::{Error, GitHub, Result, run::Run};

/// What an action applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemKind {
    /// An issue.
    Issue,
    /// A pull request.
    PullRequest,
}

impl ItemKind {
    fn command(self) -> &'static str {
        match self {
            Self::Issue => "issue",
            Self::PullRequest => "pr",
        }
    }
}

/// How the commits of a pull request are merged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeMethod {
    /// Keep every commit and add a merge commit.
    Merge,
    /// Combine them into one commit.
    Squash,
    /// Replay them on the base branch.
    Rebase,
}

impl MergeMethod {
    fn flag(self) -> &'static str {
        match self {
            Self::Merge => "--merge",
            Self::Squash => "--squash",
            Self::Rebase => "--rebase",
        }
    }
}

impl GitHub {
    /// Opens a new issue and returns its number.
    ///
    /// # Errors
    ///
    /// Fails if the title is empty, `gh` is missing or signed out, or GitHub
    /// rejects it.
    pub async fn create_issue(&self, title: &str, body: &str) -> Result<u64> {
        let title = format!("--title={}", required(title)?);
        let url = self
            .act(["issue", "create", &title, "--body-file=-"], Some(body))
            .await?;
        // `gh` prints the address of the new issue.
        url.rsplit('/')
            .next()
            .and_then(|number| number.parse().ok())
            .ok_or_else(|| Error::Response(url.clone()))
    }

    /// Replaces the title, the description or both. `None` keeps the current
    /// one.
    ///
    /// # Errors
    ///
    /// Fails if the new title is empty or GitHub rejects the change.
    pub async fn edit_issue(
        &self,
        number: u64,
        title: Option<&str>,
        body: Option<&str>,
    ) -> Result<()> {
        if title.is_none() && body.is_none() {
            return Ok(());
        }
        let number = number.to_string();
        let title = title
            .map(|title| required(title).map(|title| format!("--title={title}")))
            .transpose()?;
        let mut args = vec!["issue", "edit", &number];
        args.extend(title.as_deref());
        if body.is_some() {
            args.push("--body-file=-");
        }
        self.act(args, body).await?;
        Ok(())
    }

    /// Adds a comment.
    ///
    /// # Errors
    ///
    /// Fails if the comment is empty or GitHub rejects it.
    pub async fn comment(&self, kind: ItemKind, number: u64, body: &str) -> Result<()> {
        let body = required(body)?;
        let number = number.to_string();
        let args = [kind.command(), "comment", &number, "--body-file=-"];
        self.act(args, Some(body)).await?;
        Ok(())
    }

    /// Closes without merging.
    ///
    /// # Errors
    ///
    /// Fails if GitHub rejects it.
    pub async fn close(&self, kind: ItemKind, number: u64) -> Result<()> {
        let number = number.to_string();
        self.act([kind.command(), "close", &number], None).await?;
        Ok(())
    }

    /// Opens again something closed.
    ///
    /// # Errors
    ///
    /// Fails if GitHub rejects it, for example once merged.
    pub async fn reopen(&self, kind: ItemKind, number: u64) -> Result<()> {
        let number = number.to_string();
        self.act([kind.command(), "reopen", &number], None).await?;
        Ok(())
    }

    /// Merges a pull request. Only call this after the user confirmed it.
    ///
    /// `reviewed_commit` is the
    /// [`head_commit`](crate::PullRequest::head_commit) the user was shown:
    /// if more commits arrived since, GitHub refuses the merge.
    ///
    /// # Errors
    ///
    /// Fails if the commit id is malformed or outdated, or GitHub does not
    /// allow the merge (conflicts, required checks or reviews).
    pub async fn merge(
        &self,
        number: u64,
        method: MergeMethod,
        reviewed_commit: &str,
    ) -> Result<()> {
        // An empty value would silently skip the check.
        let is_id = matches!(reviewed_commit.len(), 40 | 64)
            && reviewed_commit.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !is_id {
            return Err(Error::InvalidCommit(reviewed_commit.to_owned()));
        }
        let number = number.to_string();
        let guard = format!("--match-head-commit={reviewed_commit}");
        self.act(["pr", "merge", &number, method.flag(), &guard], None)
            .await?;
        Ok(())
    }

    /// Runs a command that changes something and returns what it printed.
    async fn act<'a>(
        &self,
        args: impl IntoIterator<Item = &'a str>,
        input: Option<&str>,
    ) -> Result<String> {
        let mut run = Run::gh(&self.program, &self.dir, args);
        if let Some(input) = input {
            run = run.input(input.as_bytes().to_vec());
        }
        Ok(self.execute(run).await?.line())
    }
}

fn required(text: &str) -> Result<&str> {
    if text.trim().is_empty() {
        Err(Error::EmptyText)
    } else {
        Ok(text)
    }
}
