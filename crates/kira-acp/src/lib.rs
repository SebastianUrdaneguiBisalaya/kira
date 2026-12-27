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

use kira_core::{AgentEvent, PermissionMode, ProviderId, ToolKind};
use serde_json::Value;

pub use session::{commands, efforts, open, settings};
pub use settings::{Choice, Settings};
pub use tool::{Folder, ToolCall, one_line};

/// How to start a CLI as an ACP server.
#[derive(Clone, Copy, Debug)]
pub struct Launch<'a> {
    /// The executable.
    pub program: &'a Path,
    /// Arguments that make it speak the protocol.
    pub args: &'a [&'a str],
    /// Variables for this process only, for a CLI that is configured with them.
    pub env: &'a [(&'a str, &'a str)],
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

/// News of a subagent, from a CLI that reports each one apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    /// The CLI's id of the subagent, the one [`Dialect::subagent_of`] returns.
    pub id: String,
    /// What it does, in a few words.
    pub name: String,
    /// Whether it works. One that finished may work again.
    pub working: bool,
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

    /// Whether a call already says what it does. One that does not is shown once it does.
    fn is_described(&self, call: &ToolCall) -> bool {
        let _ = call;
        true
    }

    /// Whether the CLI takes a message while it waits for the user to answer it. If it does not,
    /// Kira keeps the message until then.
    fn takes_prompts_while_asking(&self) -> bool {
        true
    }

    /// Whether the CLI itself refuses every change while planning. If it does not, Kira refuses
    /// whatever may change something.
    fn plans_without_changes(&self) -> bool {
        false
    }

    /// Extensions of the protocol Kira tells the CLI it understands, or nothing.
    fn extensions(&self) -> Value {
        Value::Null
    }

    /// The method that adds a message to the turn in progress, for a CLI that does not take
    /// another `session/prompt` until the turn ends.
    fn steering(&self) -> Option<&'static str> {
        None
    }

    /// What a notification that is not in the protocol says about a subagent. With a CLI that
    /// sends them, a turn lasts until its subagents end: they go on when the agent stops.
    fn child(&self, method: &str, params: &Value) -> Option<Child> {
        let _ = (method, params);
        None
    }

    /// What the CLI adds, out of the protocol, to the news of a session when it tries a failed
    /// request again: [`AgentEvent::Retrying`], or `None` if it says something else.
    fn retry(&self, meta: &Value) -> Option<AgentEvent> {
        let _ = meta;
        None
    }

    /// What a finished call says to the user, such as a plan written to a file of the CLI.
    fn said(&self, call: &ToolCall) -> Option<String> {
        let _ = call;
        None
    }
}
