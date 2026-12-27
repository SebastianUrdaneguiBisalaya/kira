//! Client of the Agent Client Protocol (ACP): JSON-RPC over the input and output of a CLI, one
//! message per line. See <https://agentclientprotocol.com>.
//!
//! It owns what every CLI that speaks it has in common: the process, the messages, the turns, the
//! permissions and the questions. What a CLI does its own way is in the [`Dialect`] its driver
//! gives. The CLI handles its own sign-in: this crate never asks it to authenticate.

#![warn(missing_docs)]

mod approval;
mod connection;
mod question;
mod session;
mod settings;
mod tool;
mod translate;
mod turns;

use std::path::Path;

use kira_core::{PermissionMode, ProviderId, ToolKind};

pub use session::{commands, open, settings};
pub use settings::{Choice, Settings};
pub use tool::{Folder, ToolCall, one_line};

/// How to start a CLI as an ACP server.
#[derive(Clone, Copy, Debug)]
pub struct Launch<'a> {
    /// The executable.
    pub program: &'a Path,
    /// Arguments that make it speak the protocol.
    pub args: &'a [&'a str],
}

/// A tool call in Kira's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    /// Name of the tool, also the one a permission is remembered by.
    pub name: String,
    /// What it uses.
    pub kind: ToolKind,
    /// One line that says what it does.
    pub summary: String,
}

/// What a tool call is for Kira.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// A tool, shown as such.
    Tool(Described),
    /// It starts a subagent with this name.
    Subagent(String),
    /// Nothing to show: Kira already shows it some other way.
    Hidden,
}

/// What a CLI does its own way within the protocol.
pub trait Dialect: Send + Sync + 'static {
    /// The provider, named when nobody is signed in.
    fn provider(&self) -> ProviderId;

    /// The CLI's id of a permission mode. It must ask at least as much as Kira's.
    fn mode(&self, mode: PermissionMode) -> &'static str;

    /// What a tool call of the session's agent, or of a subagent, is.
    fn meaning(&self, call: &ToolCall, folder: &Folder) -> Meaning;

    /// The CLI's id of the subagent that makes the call `id`, or `None` if the main agent does.
    fn subagent_of<'a>(&self, id: &'a str) -> Option<&'a str> {
        let _ = id;
        None
    }

    /// What a finished call says to the user, such as a plan written to a file of the CLI.
    fn said(&self, call: &ToolCall) -> Option<String> {
        let _ = call;
        None
    }
}
