//! What the manager reports to the UI.

use std::time::Duration;

use kira_core::{AgentEvent, ProviderId, SessionId, SessionState, Subagent};
use kira_storage::{TaskSummary, TurnExtensions};
use serde::{Deserialize, Serialize};

/// The user's answers to the agent's questions, as stored in the history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Answered {
    /// The message they were stored as.
    pub message_id: i64,
    /// Each question with its answers.
    pub text: String,
}

/// A change in one session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionUpdate {
    /// Session that changed.
    pub session_id: SessionId,
    /// What changed.
    pub change: Change,
}

/// Kind of change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    /// The session was just created, so lists must read it.
    Created,
    /// The session moved to another state.
    State {
        /// The new state.
        state: SessionState,
    },
    /// Sessions in this one's folder are on another branch, so lists must read them again.
    Branch,
    /// The session got the title its agent wrote, so lists must read it again.
    Title,
    /// The agent did something.
    Event {
        /// What it did.
        event: AgentEvent,
    },
    /// A turn that used skills or MCP tools finished. Turns that used none
    /// send nothing.
    Extensions {
        /// What it used.
        extensions: TurnExtensions,
    },
    /// A task the agent gave to another one started or ended.
    Task {
        /// The task as it is now.
        task: TaskSummary,
    },
    /// The agent finished without giving a task to some of the agents that a message mentions.
    NotStarted {
        /// The message.
        message_id: i64,
        /// Those agents.
        agents: Vec<ProviderId>,
    },
}

/// A subagent that has not finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct RunningSubagent {
    /// Which one.
    pub subagent: Subagent,
    /// How long it has been running.
    #[ts(type = "{ secs: number, nanos: number }")]
    pub elapsed: Duration,
}

/// Where a new session works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Workspace {
    /// The project folder itself.
    ProjectFolder,
    /// A git worktree of its own.
    NewWorktree,
}
