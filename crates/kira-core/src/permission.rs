//! Approval of the agent's actions.

use serde::{Deserialize, Serialize};

use crate::PermissionId;

/// The agent wants to do something and waits for the user to decide.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PermissionRequest {
    /// Identifier to answer with.
    pub id: PermissionId,
    /// Tool name as the provider calls it.
    pub tool: String,
    /// One line describing the action.
    pub summary: String,
    /// Everything the tool would receive, never shortened: the user must be
    /// able to see exactly what they approve.
    pub detail: String,
}

/// The user's answer. It applies to that one request only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum PermissionDecision {
    /// Do it.
    Allow,
    /// Do not do it. The agent is told and continues.
    Deny,
}
