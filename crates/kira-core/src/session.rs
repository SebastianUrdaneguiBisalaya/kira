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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfig {
    /// Directory the agent works in: a project folder or a worktree.
    pub working_dir: PathBuf,
    /// Model to use.
    pub model: ModelId,
    /// How much the agent may do without asking.
    pub permission_mode: PermissionMode,
}
