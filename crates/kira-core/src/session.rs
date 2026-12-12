//! Settings and state of a session.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::ModelId;

/// How much the agent may do without asking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum PermissionMode {
    /// Every action that changes something needs approval. The safe default.
    #[default]
    Ask,
    /// File edits are applied directly; other actions still need approval.
    AcceptEdits,
    /// The agent reads and proposes, but changes nothing.
    Plan,
}

/// How much the agent thinks before it answers: more is slower and costs more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    /// Quick answers.
    Low,
    /// Balanced.
    Medium,
    /// Careful.
    High,
    /// Very careful.
    #[serde(rename = "xhigh")]
    #[ts(rename = "xhigh")]
    XHigh,
    /// As much as the model can.
    Max,
}

/// Where a session is in its lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum SessionState {
    /// The agent is working on a turn.
    Working,
    /// The agent needs the user before it can continue.
    Waiting,
    /// The last turn finished.
    Done,
}

/// Everything a driver needs to open a session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfig {
    /// Directory the agent works in: a project folder or a worktree.
    pub working_dir: PathBuf,
    /// Model to use.
    pub model: ModelId,
    /// How much the agent may do without asking.
    pub permission_mode: PermissionMode,
    /// How much it thinks. `None` leaves the provider's own default.
    pub effort: Option<Effort>,
    /// What the session has cost so far, in US dollars, as Kira recorded it. A driver whose
    /// provider keeps a running total across resumes uses it to tell what a turn added.
    pub spent_usd: f64,
}
