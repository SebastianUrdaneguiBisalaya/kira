//! What a provider offers: its models and optional features.

use serde::{Deserialize, Serialize};

use crate::{Effort, ModelId, PermissionMode};

/// A model the user can pick for a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Model {
    /// Identifier passed back to the driver.
    pub id: ModelId,
    /// Human-readable name.
    pub name: String,
    /// Levels of effort it accepts, a part of [`Capabilities::efforts`]. Empty if it has none.
    pub efforts: Vec<Effort>,
}

/// Optional features of a provider, so the UI can hide what is unsupported
/// instead of checking which provider it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Capabilities {
    /// Earlier conversations can be continued.
    pub resume: bool,
    /// The agent spawns subagents and reports them.
    pub subagents: bool,
    /// One running subagent can be stopped without ending the session.
    pub stop_subagents: bool,
    /// Messages can carry images.
    pub images: bool,
    /// The agent offers commands the user can call with `/`.
    pub commands: bool,
    /// The agent can use the tools of Kira.
    pub tools: bool,
    /// Usage events include a monetary cost.
    pub cost: bool,
    /// Permission modes the provider can enforce.
    pub permission_modes: Vec<PermissionMode>,
    /// Levels of effort the provider accepts in some model. Empty if it has no such setting.
    pub efforts: Vec<Effort>,
}
