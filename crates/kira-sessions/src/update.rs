//! What the manager reports to the UI.

use std::time::Duration;

use kira_core::{AgentEvent, SessionId, SessionState, Subagent};
use serde::{Deserialize, Serialize};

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
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    /// The session moved to another state.
    State {
        /// The new state.
        state: SessionState,
    },
    /// The agent did something.
    Event {
        /// What it did.
        event: AgentEvent,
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
