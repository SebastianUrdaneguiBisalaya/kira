//! GitHub Actions: workflow runs, their progress and their logs.

use kira_core::Page;
use serde::{Deserialize, Serialize};

use crate::{GitHub, Result};

/// Only the end of a log is kept, where the failure is explained.
const MAX_LOG_BYTES: usize = 256 * 1024;

const RUN_FIELDS: &str = "databaseId,displayTitle,workflowName,headBranch,event,status,conclusion,startedAt,updatedAt,url";

/// Where a run, job or step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum RunState {
    /// Waiting to start.
    Queued,
    /// In progress.
    Running,
    /// Finished well.
    Passed,
    /// Finished badly.
    Failed,
    /// Stopped before finishing.
    Cancelled,
    /// Did not need to run.
    Skipped,
}

impl RunState {
    /// `conclusion` is empty until `status` is `completed`.
    fn from_github(status: &str, conclusion: &str) -> Self {
        match (status, conclusion) {
            ("completed", "success" | "neutral") => Self::Passed,
            ("completed", "cancelled") => Self::Cancelled,
            ("completed", "skipped") => Self::Skipped,
            ("completed", _) => Self::Failed,
            ("in_progress", _) => Self::Running,
            _ => Self::Queued,
        }
    }
}

/// One execution of a workflow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", from = "RawRun")]
pub struct WorkflowRun {
    /// Identifier used to view, re-run or cancel it.
    pub id: u64,
    /// What it ran for, usually a commit or pull request title.
    pub title: String,
    /// Name of the workflow.
    pub workflow: String,
    /// Branch it ran on.
    pub branch: String,
    /// What triggered it, such as `push`.
    pub event: String,
    /// Where it stands.
    pub state: RunState,
    /// When it started, in RFC 3339.
    pub started_at: String,
    /// Last change, in RFC 3339. Once finished, this is when it ended.
    pub updated_at: String,
    /// Page on GitHub.
    pub url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRun {
    database_id: u64,
    display_title: String,
    workflow_name: String,
    head_branch: String,
    event: String,
    status: String,
    conclusion: Option<String>,
    started_at: String,
    updated_at: String,
    url: String,
}

impl From<RawRun> for WorkflowRun {
    fn from(raw: RawRun) -> Self {
        Self {
            id: raw.database_id,
            title: raw.display_title,
            workflow: raw.workflow_name,
            branch: raw.head_branch,
            event: raw.event,
            state: RunState::from_github(&raw.status, raw.conclusion.as_deref().unwrap_or("")),
            started_at: raw.started_at,
            updated_at: raw.updated_at,
            url: raw.url,
        }
    }
}

/// A run with the progress of its jobs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct RunDetail {
    /// The run.
    #[serde(flatten)]
    pub run: WorkflowRun,
    /// Its jobs.
    pub jobs: Vec<Job>,
}

/// One job of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(from = "RawTask")]
pub struct Job {
    /// Its name.
    pub name: String,
    /// Where it stands.
    pub state: RunState,
    /// Its steps, in order.
    pub steps: Vec<Step>,
}

/// One step of a job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(from = "RawTask")]
pub struct Step {
    /// Its name.
    pub name: String,
    /// Where it stands.
    pub state: RunState,
}

/// Jobs and steps look alike in GitHub's answer.
#[derive(Deserialize)]
struct RawTask {
    name: String,
    status: String,
    conclusion: Option<String>,
    #[serde(default)]
    steps: Vec<Step>,
}

impl From<RawTask> for Job {
    fn from(raw: RawTask) -> Self {
        Self {
            state: RunState::from_github(&raw.status, raw.conclusion.as_deref().unwrap_or("")),
            name: raw.name,
            steps: raw.steps,
        }
    }
}

impl From<RawTask> for Step {
    fn from(raw: RawTask) -> Self {
        Self {
            state: RunState::from_github(&raw.status, raw.conclusion.as_deref().unwrap_or("")),
            name: raw.name,
        }
    }
}

/// The output of failed steps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Log {
    /// The text.
    pub text: String,
    /// The beginning was left out because it was too long.
    pub truncated: bool,
}

/// What to run again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Rerun {
    /// Every job.
    All,
    /// Only the ones that failed.
    Failed,
}

impl GitHub {
    /// Workflow runs, newest first. `after` is the cursor of the previous page.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing, signed out, or the project is not on GitHub.
    pub async fn runs(&self, after: Option<u32>, limit: u32) -> Result<Page<WorkflowRun, u32>> {
        self.list(&["run", "list"], RUN_FIELDS, after, limit).await
    }

    /// One run with its jobs and steps. Ask again to follow its progress.
    ///
    /// # Errors
    ///
    /// Fails like [`runs`](Self::runs), or if it does not exist.
    pub async fn run(&self, id: u64) -> Result<RunDetail> {
        let id = id.to_string();
        let fields = format!("--json={RUN_FIELDS},jobs");
        self.query(["run", "view", &id, &fields]).await
    }

    /// Output of the steps that failed.
    ///
    /// # Errors
    ///
    /// Fails if the run is still in progress or its logs have expired.
    pub async fn failed_log(&self, id: u64) -> Result<Log> {
        let id = id.to_string();
        let args = ["run", "view", &id, "--log-failed"];
        let run = self.command(args).keep_end(MAX_LOG_BYTES);
        let output = self.execute(run).await?;
        Ok(Log {
            text: String::from_utf8_lossy(&output.stdout).into_owned(),
            truncated: output.truncated,
        })
    }

    /// Output of the steps that failed in one job, easy to read: grouped by
    /// step, without the times and colors.
    ///
    /// # Errors
    ///
    /// Fails like [`failed_log`](Self::failed_log).
    pub(crate) async fn failed_job_log(&self, job: u64) -> Result<Log> {
        let job = format!("--job={job}");
        let run = self
            .command(["run", "view", &job, "--log-failed"])
            .keep_end(MAX_LOG_BYTES);
        let output = self.execute(run).await?;
        Ok(Log {
            text: readable(&String::from_utf8_lossy(&output.stdout)),
            truncated: output.truncated,
        })
    }

    /// Runs a finished run again. Only call this when the user asks.
    ///
    /// # Errors
    ///
    /// Fails if GitHub does not allow it, for example while still running.
    pub async fn rerun(&self, id: u64, jobs: Rerun) -> Result<()> {
        let id = id.to_string();
        let mut args = vec!["run", "rerun", &id];
        if jobs == Rerun::Failed {
            args.push("--failed");
        }
        self.execute(self.command(args)).await?;
        Ok(())
    }

    /// Cancels a run in progress. Only call this when the user asks.
    ///
    /// # Errors
    ///
    /// Fails if it already finished.
    pub async fn cancel_run(&self, id: u64) -> Result<()> {
        let id = id.to_string();
        let run = self.command(["run", "cancel", &id]);
        self.execute(run).await?;
        Ok(())
    }
}

/// Rewrites the lines of `gh`, `job<tab>step<tab>time text`, as the text under
/// the name of its step.
fn readable(log: &str) -> String {
    let mut text = String::with_capacity(log.len());
    let mut current = None;
    for line in log.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(_), Some(step), Some(content)) = (parts.next(), parts.next(), parts.next())
        else {
            // The first line may have lost its beginning.
            continue;
        };
        if current != Some(step) {
            text.push_str("# ");
            text.push_str(step);
            text.push('\n');
            current = Some(step);
        }
        let content = content.trim_start_matches('\u{feff}');
        let content = match content.split_once(' ') {
            Some((time, rest)) if is_time(time) => rest,
            _ if is_time(content) => "",
            _ => content,
        };
        push_plain(&mut text, content);
        text.push('\n');
    }
    text
}

/// `2026-12-11T04:45:18.1234567Z`.
fn is_time(word: &str) -> bool {
    word.len() >= 20 && word.ends_with('Z') && word.as_bytes()[10] == b'T'
}

/// Appends a line without its terminal colors.
fn push_plain(text: &mut String, line: &str) {
    let mut parts = line.split("\u{1b}[");
    text.extend(parts.next());
    for part in parts {
        // A sequence ends with its first letter.
        let end = part.find(|c: char| ('@'..='~').contains(&c));
        text.push_str(end.map_or("", |end| &part[end + 1..]));
    }
}

/// The last whole lines of a log that fit in `limit` bytes.
pub(crate) fn end_of(mut log: Log, limit: usize) -> Log {
    if log.text.len() > limit {
        let from = log.text.ceil_char_boundary(log.text.len() - limit);
        let line = log.text[from..].find('\n').map_or(from, |at| from + at + 1);
        log.text.drain(..line);
        log.truncated = true;
    }
    log
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_log_readable() {
        let log = "cut line\n\
            test\tRun tests\t\u{feff}2026-12-11T04:45:18.1234567Z \u{1b}[31merror\u{1b}[0m: a\tb\n\
            test\tRun tests\t2026-12-11T04:45:18.1234567Z\n\
            test\tLint\tno time here\n";

        assert_eq!(
            readable(log),
            "# Run tests\nerror: a\tb\n\n# Lint\nno time here\n"
        );
    }

    #[test]
    fn keeps_the_last_whole_lines_of_a_log() {
        let log = |text: &str| Log {
            text: text.to_owned(),
            truncated: false,
        };

        let cut = end_of(log("first\nsegundañ\nlast\n"), 8);
        assert_eq!((cut.text.as_str(), cut.truncated), ("last\n", true));
        let whole = end_of(log("last\n"), 8);
        assert_eq!((whole.text.as_str(), whole.truncated), ("last\n", false));
    }

    #[test]
    fn parses_a_run_in_progress() {
        let json = r#"{
            "databaseId": 7, "displayTitle": "fix", "workflowName": "CI",
            "headBranch": "main", "event": "push", "status": "in_progress",
            "conclusion": "", "startedAt": "2026-12-11T04:45:18Z",
            "updatedAt": "2026-12-11T04:45:35Z", "url": "u",
            "jobs": [{"name": "test", "status": "in_progress", "conclusion": "", "steps": [
                {"name": "setup", "number": 1, "status": "completed", "conclusion": "success"},
                {"name": "lint", "number": 2, "status": "completed", "conclusion": "failure"},
                {"name": "docs", "number": 3, "status": "completed", "conclusion": "skipped"},
                {"name": "test", "number": 4, "status": "pending", "conclusion": ""}
            ]}]
        }"#;

        let detail: RunDetail = serde_json::from_str(json).expect("parses");

        assert_eq!(detail.run.id, 7);
        assert_eq!(detail.run.state, RunState::Running);
        let steps: Vec<_> = detail.jobs[0].steps.iter().map(|s| s.state).collect();
        assert_eq!(
            steps,
            [
                RunState::Passed,
                RunState::Failed,
                RunState::Skipped,
                RunState::Queued,
            ]
        );
    }
}
