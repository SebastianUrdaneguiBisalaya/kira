//! The contract between Kira and an agent provider.

use std::{future::Future, path::Path, pin::Pin};

use tokio::sync::mpsc;

use crate::{
    AgentEvent, Capabilities, Model, PermissionDecision, PermissionId, Prompt, ProviderId,
    QuestionId, QuestionReply, Result, ResumeToken, SessionConfig, SlashCommand, SubagentId,
    UsageLimit,
};

/// Capacity of a session's event channel. It is bounded so that a slow reader
/// applies backpressure to the driver instead of growing memory without limit.
pub const EVENT_BUFFER: usize = 256;

/// A boxed future. Needed because drivers are used as trait objects, which
/// `async fn` in traits does not allow.
pub type DriverFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

/// An open session: a way to talk to the agent and the stream of what it does.
pub struct AgentSession {
    /// Sends input to the agent and stops it.
    pub handle: Box<dyn SessionHandle>,
    /// Events in order. The channel closes when the session ends.
    pub events: mpsc::Receiver<AgentEvent>,
}

/// Controls one running session.
///
/// Dropping the handle must terminate the agent's process tree, so that no
/// process outlives Kira.
pub trait SessionHandle: Send + Sync {
    /// Sends a user message. Between turns it starts one; during a turn it
    /// waits until the agent can read it, without interrupting it.
    ///
    /// # Errors
    ///
    /// [`Error::SessionClosed`](crate::Error::SessionClosed) if the session
    /// was stopped, or an I/O error if the agent cannot be reached.
    fn send<'a>(&'a self, prompt: &'a Prompt) -> DriverFuture<'a, ()>;

    /// Answers an [`AgentEvent::PermissionRequested`]. A denied action is
    /// never executed.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownPermissionRequest`](crate::Error::UnknownPermissionRequest)
    /// if the request is not pending, or an I/O error if the agent cannot be
    /// reached.
    fn respond<'a>(
        &'a self,
        request: &'a PermissionId,
        decision: PermissionDecision,
    ) -> DriverFuture<'a, ()>;

    /// Replies to an [`AgentEvent::QuestionsAsked`] that is
    /// [`blocking`](crate::QuestionRequest::blocking); the others are answered with
    /// [`send`](Self::send). The answers match the questions in number and order.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownQuestionRequest`](crate::Error::UnknownQuestionRequest) if the request is
    /// not pending, as by default, or an I/O error if the agent cannot be reached.
    fn answer<'a>(
        &'a self,
        _request: &'a QuestionId,
        _reply: &'a QuestionReply,
    ) -> DriverFuture<'a, ()> {
        Box::pin(async { Err(crate::Error::UnknownQuestionRequest) })
    }

    /// Stops one running subagent; the session and its other subagents go on. Only providers
    /// that declare [`Capabilities::stop_subagents`](crate::Capabilities) implement it.
    ///
    /// # Errors
    ///
    /// [`Error::StopSubagentUnsupported`](crate::Error::StopSubagentUnsupported) by default, or
    /// an I/O error if the agent cannot be reached.
    fn stop_subagent<'a>(&'a self, _id: &'a SubagentId) -> DriverFuture<'a, ()> {
        Box::pin(async { Err(crate::Error::StopSubagentUnsupported) })
    }

    /// Ends the session and its processes. Stopping twice is not an error.
    ///
    /// # Errors
    ///
    /// Fails if the processes cannot be terminated.
    fn stop(&self) -> DriverFuture<'_, ()>;
}

/// An agent provider.
pub trait AgentDriver: Send + Sync {
    /// Stable identifier, stored with each session.
    fn id(&self) -> ProviderId;

    /// Name that identifies the provider to the user, such as its CLI's.
    fn name(&self) -> String;

    /// Whether its CLI is on this computer. Only looks for the executable:
    /// it is not run and no account or credential is read.
    fn is_installed(&self) -> bool;

    /// Optional features this provider supports.
    fn capabilities(&self) -> Capabilities;

    /// Models the user can choose from.
    ///
    /// # Errors
    ///
    /// Fails if the provider is not installed or cannot be queried.
    fn models(&self) -> DriverFuture<'_, Vec<Model>>;

    /// Commands and skills available in a folder. Empty for providers
    /// without them.
    ///
    /// # Errors
    ///
    /// Fails if the provider is not installed or does not answer.
    fn commands<'a>(&'a self, working_dir: &'a Path) -> DriverFuture<'a, Vec<SlashCommand>> {
        let _ = working_dir;
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The usage limits of the account as they are now, asked without sending a message to a
    /// model. Empty for an account or a provider without them.
    ///
    /// # Errors
    ///
    /// Fails if the provider is not installed or does not say them.
    fn limits(&self) -> DriverFuture<'_, Vec<UsageLimit>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// A short title for the conversation that starts with `message`, written by a small model
    /// apart from any session. `None` for a provider that cannot write one.
    ///
    /// # Errors
    ///
    /// Fails if the provider is not installed or does not answer.
    fn title<'a>(&'a self, _message: &'a str) -> DriverFuture<'a, Option<String>> {
        Box::pin(async { Ok(None) })
    }

    /// Opens a new session.
    ///
    /// # Errors
    ///
    /// Fails if the provider is not installed or signed in, or rejects the
    /// configuration.
    fn start(&self, config: SessionConfig) -> DriverFuture<'_, AgentSession>;

    /// Continues an earlier conversation.
    ///
    /// # Errors
    ///
    /// As [`start`](Self::start), and
    /// [`Error::ResumeUnsupported`](crate::Error::ResumeUnsupported) if the
    /// provider cannot resume.
    fn resume(&self, token: ResumeToken, config: SessionConfig) -> DriverFuture<'_, AgentSession>;
}
