//! Approval of the agent's actions.

use serde::{Deserialize, Serialize};

use crate::{PermissionId, SubagentId};

/// The agent wants to do something and waits for the user to decide.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PermissionRequest {
    /// Identifier to answer with.
    pub id: PermissionId,
    /// The subagent that asks, or `None` if the main agent does.
    pub subagent: Option<SubagentId>,
    /// Tool name as the provider calls it.
    pub tool: String,
    /// One line describing the action.
    pub summary: String,
    /// Everything the tool would receive, never shortened: the user must be
    /// able to see exactly what they approve.
    pub detail: String,
    /// Whether `detail` shows an edit, with `-` and `+` before the lines it removes and adds. In
    /// anything else, such as a command, those marks are part of the text.
    pub shows_diff: bool,
}

/// The user's answer. `Allow` and `Deny` apply to that one request only.
///
/// Drivers only ever receive `Allow` and `Deny`: the session manager turns `AllowAlways` into
/// `Allow` and remembers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum PermissionDecision {
    /// Do it.
    Allow,
    /// Do it, and do not ask again for this tool in this session, until Kira quits.
    AllowAlways,
    /// Do not do it. The agent is told and continues.
    Deny,
}
