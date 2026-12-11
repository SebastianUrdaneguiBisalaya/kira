//! Commands the user can call by typing `/`.

use serde::{Deserialize, Serialize};

/// A command or skill the agent offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SlashCommand {
    /// What follows the `/`.
    pub name: String,
    /// What it does.
    pub description: String,
    /// Placeholder for what may follow it, empty if it takes nothing.
    pub argument_hint: String,
}
