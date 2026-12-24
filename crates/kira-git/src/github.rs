//! Issues and pull requests, read through the user's `gh`.
//!
//! `gh` keeps its own sign-in; no token passes through here. Changes live in
//! the actions module.

use std::{env, ffi::OsStr, path::PathBuf};

use kira_core::{Page, page_size};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

use crate::{
    Error, Repository, Result,
    run::{Output, Run},
};

/// Most entries reachable by paging; `gh` re-reads all previous ones.
const MAX_LISTED: u32 = 1000;
/// Most comments returned with an issue or pull request, the latest ones.
const MAX_COMMENTS: usize = 100;
/// Exit code of `gh` when it needs a sign-in.
const SIGN_IN_REQUIRED: i32 = 4;

const ISSUE_FIELDS: &str = "number,title,state,author,labels,updatedAt,url";
pub(crate) const PULL_REQUEST_FIELDS: &str =
    "number,title,state,author,labels,updatedAt,url,isDraft,headRefName,baseRefName,headRefOid";

/// Which entries to list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Filter {
    /// Still open.
    #[default]
    Open,
    /// Closed or merged.
    Closed,
    /// Everything.
    All,
}

impl Filter {
    fn flag(self) -> &'static str {
        match self {
            Self::Open => "--state=open",
            Self::Closed => "--state=closed",
            Self::All => "--state=all",
        }
    }
}

/// Where an issue or pull request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all(serialize = "camelCase", deserialize = "UPPERCASE"))]
#[ts(rename_all = "camelCase")]
pub enum ItemState {
    /// Open.
    Open,
    /// Closed without merging.
    Closed,
    /// Merged.
    Merged,
}

/// A label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Label {
    /// Its text.
    pub name: String,
    /// Hex color without `#`, as set on GitHub.
    pub color: String,
}

/// An issue as listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// Number in the repository.
    pub number: u64,
    /// Title.
    pub title: String,
    /// State.
    pub state: ItemState,
    /// Who opened it, unless the account was deleted.
    #[serde(deserialize_with = "login")]
    pub author: Option<String>,
    /// Labels.
    pub labels: Vec<Label>,
    /// Last activity, in RFC 3339.
    pub updated_at: String,
    /// Page on GitHub.
    pub url: String,
}

/// A pull request as listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    /// What it shares with issues.
    #[serde(flatten)]
    pub issue: Issue,
    /// Not ready for review.
    pub is_draft: bool,
    /// Branch with the changes.
    pub head_ref_name: String,
    /// Branch they would be merged into.
    pub base_ref_name: String,
    /// Latest commit of the changes. Merging requires it.
    #[serde(rename(deserialize = "headRefOid"))]
    pub head_commit: String,
}

/// A comment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    /// Who wrote it.
    #[serde(deserialize_with = "login")]
    pub author: Option<String>,
    /// Markdown text.
    pub body: String,
    /// When, in RFC 3339.
    pub created_at: String,
}

/// An issue with its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct IssueDetail {
    /// The issue.
    #[serde(flatten)]
    pub issue: Issue,
    /// Markdown description.
    pub body: String,
    /// Latest comments, oldest first.
    pub comments: Vec<Comment>,
}

/// A pull request with what is needed to decide about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestDetail {
    /// The pull request.
    #[serde(flatten)]
    pub pull_request: PullRequest,
    /// Markdown description.
    pub body: String,
    /// Latest comments, oldest first.
    pub comments: Vec<Comment>,
    /// Lines added.
    pub additions: u64,
    /// Lines removed.
    pub deletions: u64,
    /// CI results of the latest commit.
    #[serde(rename(deserialize = "statusCheckRollup"))]
    pub checks: Vec<Check>,
    /// Someone reviewed it, so it may have comments on its lines.
    #[serde(default, rename(deserialize = "reviews"), deserialize_with = "any")]
    pub reviewed: bool,
}

/// One CI job or status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(from = "RawCheck")]
pub struct Check {
    /// Its name.
    pub name: String,
    /// How it went.
    pub result: CheckResult,
}

/// Outcome of a check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum CheckResult {
    /// Passed, or did not need to run.
    Passed,
    /// Did not pass.
    Failed,
    /// Not finished.
    Pending,
}

/// GitHub reports two shapes: check runs and commit statuses.
#[derive(Deserialize)]
struct RawCheck {
    name: Option<String>,
    context: Option<String>,
    conclusion: Option<String>,
    state: Option<String>,
}

impl From<RawCheck> for Check {
    fn from(raw: RawCheck) -> Self {
        // A check run has no conclusion until it finishes.
        let outcome = raw.conclusion.or(raw.state).unwrap_or_default();
        let result = match outcome.as_str() {
            "SUCCESS" | "NEUTRAL" | "SKIPPED" => CheckResult::Passed,
            "" | "PENDING" | "EXPECTED" => CheckResult::Pending,
            _ => CheckResult::Failed,
        };
        Self {
            name: raw.name.or(raw.context).unwrap_or_default(),
            result,
        }
    }
}

/// Whether a list has entries.
fn any<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<bool, D::Error> {
    let entries = Vec::<serde::de::IgnoredAny>::deserialize(deserializer)?;
    Ok(!entries.is_empty())
}

fn login<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    struct Account {
        login: String,
    }
    let account = Option::<Account>::deserialize(deserializer)?;
    Ok(account.map(|a| a.login).filter(|login| !login.is_empty()))
}

/// One repository on GitHub: the one behind a local folder, or any other
/// through [`GitHubAccount::repository`](crate::GitHubAccount::repository).
#[derive(Clone, Debug)]
pub struct GitHub {
    pub(crate) program: PathBuf,
    pub(crate) dir: PathBuf,
    /// `owner/name` when it is not the one in `dir`.
    pub(crate) repository: Option<String>,
}

impl Repository {
    /// GitHub access for this repository, using the installed `gh`.
    pub fn github(&self) -> GitHub {
        GitHub::with_program(self, locate())
    }
}

impl GitHub {
    /// Uses a specific `gh` executable.
    pub fn with_program(repository: &Repository, program: PathBuf) -> Self {
        Self {
            program,
            dir: repository.root.clone(),
            repository: None,
        }
    }

    /// Checks that `gh` is installed and signed in.
    ///
    /// # Errors
    ///
    /// [`Error::NotInstalled`] or [`Error::NotSignedIn`].
    pub async fn check(&self) -> Result<()> {
        let output = self
            .command(["auth", "status", "--active"])
            .output()
            .await?;
        if output.success {
            Ok(())
        } else {
            Err(Error::NotSignedIn)
        }
    }

    /// Issues, newest first. `after` is the cursor of the previous page.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing, signed out, or the project is not on GitHub.
    pub async fn issues(
        &self,
        filter: Filter,
        after: Option<u32>,
        limit: u32,
    ) -> Result<Page<Issue, u32>> {
        let command = ["issue", "list", filter.flag()];
        self.list(&command, ISSUE_FIELDS, after, limit).await
    }

    /// Pull requests, newest first. `after` is the cursor of the previous page.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing, signed out, or the project is not on GitHub.
    pub async fn pull_requests(
        &self,
        filter: Filter,
        after: Option<u32>,
        limit: u32,
    ) -> Result<Page<PullRequest, u32>> {
        let command = ["pr", "list", filter.flag()];
        self.list(&command, PULL_REQUEST_FIELDS, after, limit).await
    }

    /// The newest pull request, open or not, whose changes are on `branch`;
    /// `None` if there is none. Asks `gh` for that one only, so a long list is
    /// never paged.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidBranchName`] for an empty name or one that would read as
    /// an option. Otherwise fails like [`pull_requests`](Self::pull_requests).
    pub async fn pull_request_of_branch(&self, branch: &str) -> Result<Option<PullRequest>> {
        if branch.is_empty() || branch.starts_with('-') {
            return Err(Error::InvalidBranchName(branch.to_owned()));
        }
        let head = format!("--head={branch}");
        let fields = format!("--json={PULL_REQUEST_FIELDS}");
        let args = [
            "pr",
            "list",
            "--state=all",
            "--limit=1",
            head.as_str(),
            fields.as_str(),
        ];
        let found: Vec<PullRequest> = self.query(args).await?;
        Ok(found.into_iter().next())
    }

    /// One issue with its text and comments.
    ///
    /// # Errors
    ///
    /// Fails like [`issues`](Self::issues), or if it does not exist.
    pub async fn issue(&self, number: u64) -> Result<IssueDetail> {
        let fields = format!("--json={ISSUE_FIELDS},body,comments");
        let number = number.to_string();
        let mut detail: IssueDetail = self.query(["issue", "view", &number, &fields]).await?;
        keep_latest(&mut detail.comments);
        Ok(detail)
    }

    /// One pull request with its text, comments, size and checks.
    ///
    /// # Errors
    ///
    /// Fails like [`pull_requests`](Self::pull_requests), or if it does not
    /// exist.
    pub async fn pull_request(&self, number: u64) -> Result<PullRequestDetail> {
        let fields = format!(
            "--json={PULL_REQUEST_FIELDS},body,comments,additions,deletions,statusCheckRollup,reviews"
        );
        let number = number.to_string();
        let mut detail: PullRequestDetail = self.query(["pr", "view", &number, &fields]).await?;
        keep_latest(&mut detail.comments);
        Ok(detail)
    }

    /// A page of what `command` lists.
    pub(crate) async fn list<T: DeserializeOwned>(
        &self,
        command: &[&str],
        fields: &str,
        after: Option<u32>,
        limit: u32,
    ) -> Result<Page<T, u32>> {
        let skip = after.unwrap_or(0).min(MAX_LISTED);
        let size = page_size(limit);
        // One extra tells whether there is another page.
        let wanted = format!("--limit={}", skip + size + 1);
        let fields = format!("--json={fields}");
        let args = command.iter().copied().chain([&*wanted, &*fields]);
        let mut items: Vec<T> = self.query(args).await?;
        items.drain(..items.len().min(skip as usize));
        let mut page = Page::from_overfetch(items, size, |_| skip + size);
        page.next = page.next.filter(|&next| next < MAX_LISTED);
        Ok(page)
    }

    pub(crate) async fn query<'a, T: DeserializeOwned>(
        &self,
        args: impl IntoIterator<Item = &'a str>,
    ) -> Result<T> {
        let run = self.command(args);
        let output = self.execute(run).await?;
        serde_json::from_slice(&output.stdout).map_err(|error| Error::Response(error.to_string()))
    }

    /// A `gh` command aimed at this repository.
    pub(crate) fn command<I, S>(&self, args: I) -> Run
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let run = Run::gh(&self.program, &self.dir, args);
        match &self.repository {
            Some(name) => run.env("GH_REPO", name),
            None => run,
        }
    }

    /// Runs `gh`, turning a failure into an error.
    pub(crate) async fn execute(&self, run: Run) -> Result<Output> {
        let output = run.output().await?;
        if output.code == Some(SIGN_IN_REQUIRED) {
            return Err(Error::NotSignedIn);
        }
        if !output.success {
            return Err(output.error());
        }
        Ok(output)
    }
}

fn keep_latest(comments: &mut Vec<Comment>) {
    let excess = comments.len().saturating_sub(MAX_COMMENTS);
    comments.drain(..excess);
}

/// Apps opened from the desktop do not get the shell's `PATH`.
pub(crate) fn locate() -> PathBuf {
    let name = if cfg!(windows) { "gh.exe" } else { "gh" };
    let path = env::var_os("PATH").unwrap_or_default();
    let usual = [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/home/linuxbrew/.linuxbrew/bin",
    ];
    env::split_paths(&path)
        .chain(usual.map(PathBuf::from))
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_pull_request() {
        let json = r#"{
            "number": 26, "title": "t", "state": "MERGED",
            "author": {"id": "x", "login": "octo", "is_bot": false},
            "labels": [{"id": "l", "name": "bug", "color": "d73a4a"}],
            "updatedAt": "2026-12-11T05:01:50Z", "url": "https://github.com/o/r/pull/26",
            "isDraft": false, "headRefName": "feat/x", "baseRefName": "main", "headRefOid": "abc",
            "body": "text", "additions": 12, "deletions": 3,
            "comments": [{"author": null, "body": "hi", "createdAt": "2026-12-11T00:00:00Z"}],
            "statusCheckRollup": [
                {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "SUCCESS"},
                {"__typename": "CheckRun", "name": "lint", "status": "IN_PROGRESS", "conclusion": ""},
                {"__typename": "StatusContext", "context": "deploy", "state": "FAILURE"}
            ],
            "reviews": [{"author": {"login": "octo"}, "body": "", "state": "COMMENTED"}]
        }"#;

        let detail: PullRequestDetail = serde_json::from_str(json).expect("parses");

        let issue = &detail.pull_request.issue;
        assert_eq!(issue.state, ItemState::Merged);
        assert_eq!(issue.author.as_deref(), Some("octo"));
        assert_eq!(issue.labels[0].name, "bug");
        assert_eq!(detail.pull_request.head_ref_name, "feat/x");
        assert_eq!(detail.pull_request.head_commit, "abc");
        assert_eq!(detail.comments[0].author, None);
        assert!(detail.reviewed);
        let checks: Vec<_> = detail
            .checks
            .iter()
            .map(|c| (c.name.as_str(), c.result))
            .collect();
        assert_eq!(
            checks,
            [
                ("test", CheckResult::Passed),
                ("lint", CheckResult::Pending),
                ("deploy", CheckResult::Failed),
            ]
        );
    }
}
