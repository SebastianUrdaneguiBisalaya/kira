//! What a pull request asks to fix: its failed checks and the comments on it.
//!
//! It is meant for an agent, so everything is bounded.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::task::JoinSet;

use crate::{
    Check, CheckResult, Error, GitHub, Result,
    github_runs::{Log, end_of},
};

/// Failed checks whose log is read; the others are only named.
const MAX_LOGS: usize = 5;
/// Kept of each log, from its end.
const MAX_LOG_BYTES: usize = 12 * 1024;
/// Kept of each comment, from its start.
const MAX_BODY_BYTES: usize = 4 * 1024;
/// Kept of all the general comments, and of all the ones on lines.
const MAX_COMMENTS_BYTES: usize = 48 * 1024;

/// `gh` replaces `{owner}` and `{repo}` with the repository it is aimed at.
const QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){\
repository(owner:$owner,name:$name){pullRequest(number:$number){\
commits(last:1){nodes{commit{statusCheckRollup{contexts(last:100){nodes{\
...on CheckRun{name conclusion detailsUrl}\
...on StatusContext{context state targetUrl}}}}}}}\
comments(last:50){totalCount nodes{author{__typename login}body createdAt isMinimized}}\
reviews(last:50){totalCount nodes{author{__typename login}body createdAt isMinimized}}\
reviewThreads(last:100){totalCount nodes{isResolved isOutdated path line originalLine \
comments(first:20){totalCount nodes{author{__typename login}body createdAt isMinimized}}}}}}}";

/// What a pull request asks to fix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Feedback {
    /// Checks of the latest commit that did not pass.
    pub failures: Vec<FailedCheck>,
    /// General comments and reviews, oldest first.
    pub comments: Vec<FeedbackComment>,
    /// Conversations on lines that nobody marked as resolved.
    pub threads: Vec<ReviewThread>,
    /// There was more than what fits: the oldest comments were left out.
    pub truncated: bool,
}

/// A check that did not pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct FailedCheck {
    /// Its name.
    pub name: String,
    /// Where to read more about it.
    pub url: Option<String>,
    /// The output of its failed steps. Only GitHub Actions has it, once the
    /// job has finished and until it expires.
    pub log: Option<Log>,
}

/// A comment on a pull request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackComment {
    /// Who wrote it, unless the account was deleted.
    pub author: Option<String>,
    /// It was written by an app, not by a person.
    pub bot: bool,
    /// Markdown text.
    pub body: String,
    /// When, in RFC 3339.
    pub created_at: String,
}

/// A conversation on a line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct ReviewThread {
    /// The file.
    pub path: String,
    /// The line, unless the conversation is about the whole file. If the code
    /// changed since, the one it had then.
    pub line: Option<u32>,
    /// The code changed since.
    pub outdated: bool,
    /// What was said, oldest first. Never empty.
    pub comments: Vec<FeedbackComment>,
}

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: RepositoryNode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepositoryNode {
    pull_request: PullRequestNode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequestNode {
    commits: Nodes<CommitNode>,
    comments: Nodes<RawComment>,
    reviews: Nodes<RawComment>,
    review_threads: Nodes<RawThread>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", bound = "T: DeserializeOwned")]
struct Nodes<T> {
    nodes: Vec<T>,
    #[serde(default)]
    total_count: usize,
}

impl<T> Nodes<T> {
    /// GitHub has more than the ones it was asked for.
    fn incomplete(&self) -> bool {
        self.total_count > self.nodes.len()
    }
}

#[derive(Deserialize)]
struct CommitNode {
    commit: Commit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Commit {
    status_check_rollup: Option<Rollup>,
}

#[derive(Deserialize)]
struct Rollup {
    contexts: Nodes<RawContext>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawContext {
    #[serde(flatten)]
    check: Check,
    details_url: Option<String>,
    target_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawComment {
    author: Option<Author>,
    body: String,
    created_at: String,
    /// Hidden on GitHub, as spam or as no longer relevant.
    is_minimized: bool,
}

#[derive(Deserialize)]
struct Author {
    #[serde(rename = "__typename")]
    kind: String,
    login: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawThread {
    is_resolved: bool,
    is_outdated: bool,
    path: String,
    line: Option<u32>,
    original_line: Option<u32>,
    comments: Nodes<RawComment>,
}

impl GitHub {
    /// Reads what a pull request asks to fix. A log that cannot be read is
    /// left out: the failure still counts.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing or signed out, or the pull request does not
    /// exist.
    pub async fn feedback(&self, number: u64) -> Result<Feedback> {
        let number = format!("number={number}");
        let query = format!("query={QUERY}");
        // `-F` types the number and fills in the repository; `-f` sends text
        // as it is.
        let answer: Answer = self
            .query([
                "api",
                "graphql",
                "-F",
                "owner={owner}",
                "-F",
                "name={repo}",
                "-F",
                &number,
                "-f",
                &query,
            ])
            .await?;
        let found = answer.data.repository.pull_request;

        let mut truncated = found.comments.incomplete()
            || found.reviews.incomplete()
            || found.review_threads.incomplete();
        // An approval or a review that only comments on lines has no text.
        let mut comments = visible(found.comments.nodes.into_iter().chain(found.reviews.nodes));
        // RFC 3339 in UTC sorts as text.
        comments.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        let mut threads: Vec<_> = found
            .review_threads
            .nodes
            .into_iter()
            .filter(|thread| !thread.is_resolved)
            .map(|thread| {
                truncated |= thread.comments.incomplete();
                ReviewThread {
                    path: thread.path,
                    line: thread.line.or(thread.original_line),
                    outdated: thread.is_outdated,
                    comments: visible(thread.comments.nodes),
                }
            })
            .filter(|thread| !thread.comments.is_empty())
            .collect();
        truncated |= keep_newest(&mut comments, |comment| comment.body.len());
        truncated |= keep_newest(&mut threads, |thread| {
            thread
                .comments
                .iter()
                .map(|comment| comment.body.len())
                .sum()
        });

        let failed = found
            .commits
            .nodes
            .into_iter()
            .filter_map(|node| node.commit.status_check_rollup)
            .flat_map(|rollup| rollup.contexts.nodes)
            .filter(|context| context.check.result == CheckResult::Failed)
            .collect();
        Ok(Feedback {
            failures: self.failures(failed).await?,
            comments,
            threads,
            truncated,
        })
    }

    /// Adds their logs to the failed checks, read at the same time.
    async fn failures(&self, failed: Vec<RawContext>) -> Result<Vec<FailedCheck>> {
        let mut failures = Vec::with_capacity(failed.len());
        // Dropping it, if the caller gives up, ends the `gh` processes.
        let mut reading = JoinSet::new();
        for context in failed {
            let url = context.details_url.or(context.target_url);
            if let Some(job) = url.as_deref().and_then(job_of)
                && reading.len() < MAX_LOGS
            {
                let github = self.clone();
                let index = failures.len();
                reading.spawn(async move { (index, github.failed_job_log(job).await) });
            }
            failures.push(FailedCheck {
                name: context.check.name,
                url,
                log: None,
            });
        }
        while let Some(read) = reading.join_next().await {
            let (index, log) = read.map_err(|error| Error::Failed(error.to_string()))?;
            failures[index].log = log
                .ok()
                .map(|log| end_of(log, MAX_LOG_BYTES))
                .filter(|log| !log.text.is_empty());
        }
        Ok(failures)
    }
}

/// The job behind a check of GitHub Actions, from an address such as
/// `https://github.com/o/r/actions/runs/1/job/2`. Other services have none.
fn job_of(url: &str) -> Option<u64> {
    let (before, job) = url.rsplit_once("/job/")?;
    if !before.contains("/actions/runs/") {
        return None;
    }
    job.split(['?', '#']).next()?.parse().ok()
}

/// The comments that say something and are not hidden.
fn visible(comments: impl IntoIterator<Item = RawComment>) -> Vec<FeedbackComment> {
    comments
        .into_iter()
        .filter(|comment| !comment.is_minimized && !comment.body.trim().is_empty())
        .map(|comment| {
            let bot = comment.author.as_ref().is_some_and(|a| a.kind == "Bot");
            FeedbackComment {
                author: comment.author.map(|author| author.login),
                bot,
                body: start_of(comment.body),
                created_at: comment.created_at,
            }
        })
        .collect()
}

fn start_of(mut body: String) -> String {
    if body.len() > MAX_BODY_BYTES {
        body.truncate(body.floor_char_boundary(MAX_BODY_BYTES));
        body.push('…');
    }
    body
}

/// Drops the first items until the rest fits. Returns whether it dropped any.
fn keep_newest<T>(items: &mut Vec<T>, size: impl Fn(&T) -> usize) -> bool {
    let mut total = 0;
    let kept = items
        .iter()
        .rev()
        .take_while(|item| {
            total += size(item);
            total <= MAX_COMMENTS_BYTES
        })
        .count();
    let excess = items.len() - kept;
    items.drain(..excess);
    excess > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_job_only_in_addresses_of_github_actions() {
        let job = "https://github.com/o/r/actions/runs/1/job/22";
        assert_eq!(job_of(job), Some(22));
        assert_eq!(job_of(&format!("{job}?pr=7")), Some(22));
        assert_eq!(job_of("https://ci.example.com/job/22"), None);
        assert_eq!(job_of("https://github.com/o/r/actions/runs/1"), None);
        assert_eq!(
            job_of("https://github.com/o/r/actions/runs/1/job/--x"),
            None
        );
    }

    #[test]
    fn drops_the_oldest_comments_that_do_not_fit() {
        let mut items = vec![MAX_COMMENTS_BYTES, 10, MAX_COMMENTS_BYTES - 10];
        assert!(keep_newest(&mut items, |size| *size));
        assert_eq!(items, [10, MAX_COMMENTS_BYTES - 10]);
        assert!(!keep_newest(&mut items, |size| *size));
    }

    #[test]
    fn cuts_a_long_comment_between_characters() {
        let cut = start_of("ñ".repeat(MAX_BODY_BYTES));
        assert!(cut.ends_with("ñ…"));
        assert!(cut.len() <= MAX_BODY_BYTES + '…'.len_utf8());
    }
}
