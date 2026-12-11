//! What kind of tool an agent used, in terms every provider can map to.

use serde::{Deserialize, Serialize};

/// What a tool call uses. Drivers map their provider's tool names to this;
/// a name they do not recognize is [`Builtin`](Self::Builtin), never a guess.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolKind {
    /// Part of the agent itself, such as reading or editing files.
    #[default]
    Builtin,
    /// A skill.
    Skill {
        /// Its name.
        name: String,
        /// The plugin that provides it, when the provider says so.
        plugin: Option<String>,
    },
    /// A tool of an MCP server.
    Mcp {
        /// The server.
        server: String,
        /// The tool.
        tool: String,
        /// The plugin that provides the server, when the provider says so.
        plugin: Option<String>,
    },
}

/// How many times a turn used a skill or MCP tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct ExtensionUse {
    /// What was used. Never [`ToolKind::Builtin`].
    pub tool: ToolKind,
    /// How many times.
    pub count: u32,
}
