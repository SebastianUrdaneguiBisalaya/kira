//! Offers Kira's tools to the agents through a local MCP server.
//!
//! MCP is a standard, so any agent that speaks it can use the tools. This crate owns the server
//! and the tokens that tell its sessions apart; what the tools do is up to [`Tools`]. The server
//! is part of Kira's own process, so it cannot outlive it.

#![warn(missing_docs)]

mod protocol;
mod server;

use std::{future::Future, pin::Pin};

use kira_core::SessionId;
use serde_json::Value;

pub use server::{Access, Server};

/// A boxed future, since [`Tools`] is used as a trait object.
pub type ToolFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A tool as the agents see it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    /// Name it is called by.
    pub name: &'static str,
    /// What it does and when to use it, for the agent.
    pub description: String,
    /// JSON Schema of its input.
    pub input: Value,
    /// It changes nothing the user should approve. Some agents only run such tools while they
    /// plan, and ask the user for the others.
    pub read_only: bool,
}

/// Why a call failed.
#[derive(Debug, thiserror::Error)]
pub enum CallError {
    /// There is no such tool.
    #[error("unknown tool")]
    UnknownTool,
    /// The tool could not do it. The agent reads the reason and can try something else.
    #[error("{0}")]
    Failed(String),
}

/// What the tools do.
pub trait Tools: Send + Sync {
    /// The tools a session can use now.
    fn list<'a>(&'a self, session: &'a SessionId) -> ToolFuture<'a, Vec<Tool>>;

    /// Runs a tool for a session. The input comes from the agent and is not checked yet.
    fn call<'a>(
        &'a self,
        session: &'a SessionId,
        name: &'a str,
        input: Value,
    ) -> ToolFuture<'a, Result<Value, CallError>>;
}
