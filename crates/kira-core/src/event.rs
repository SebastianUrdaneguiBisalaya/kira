//! Messages and the events a running session streams.

use serde::{Deserialize, Serialize};

use crate::{
    PermissionId, PermissionRequest, ProviderId, QuestionId, QuestionRequest, ResumeToken,
    SubagentId, ToolCallId, ToolKind, Usage,
};

/// Who wrote a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// The person using Kira.
    User,
    /// The agent.
    Assistant,
}

/// A complete message of the conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Message {
    /// Author.
    pub role: Role,
    /// Markdown text.
    pub text: String,
}

/// A helper agent started by the session's agent: one of the provider's own, which Kira only
/// displays, or one Kira runs for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Subagent {
    /// Identifier, used to match the finish event.
    pub id: SubagentId,
    /// Short description of its task.
    pub name: String,
    /// The provider Kira runs it with, or `None` if it is the agent's own.
    pub agent: Option<ProviderId>,
}

/// One usage limit of the account, as the provider reports it: how much of a rolling window is
/// spent. Which windows exist, if any, depends on the provider and the plan.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct UsageLimit {
    /// Length of the window in minutes.
    pub window_minutes: u32,
    /// How much of it is used, from 0 to 100.
    pub used_percent: f64,
    /// When the window starts over, in milliseconds since the Unix epoch.
    pub resets_at: Option<i64>,
}

/// Something that happened in a session, in the order it happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AgentEvent {
    /// The provider accepted the session.
    Started {
        /// Value to continue this conversation later, if supported.
        resume_token: Option<ResumeToken>,
    },
    /// A fragment of the reply being generated.
    TextDelta {
        /// Text to append.
        text: String,
    },
    /// A fragment of the agent's reasoning being generated. Shown while it thinks and not
    /// stored in the history.
    ReasoningDelta {
        /// Text to append.
        text: String,
    },
    /// A finished block of reasoning. It replaces the fragments streamed for it.
    Reasoning {
        /// The complete block.
        text: String,
    },
    /// A finished message. It replaces the fragments streamed for it.
    Message {
        /// The complete message.
        message: Message,
    },
    /// The agent started using a tool.
    ToolStarted {
        /// Identifier, used to match the finish event.
        id: ToolCallId,
        /// Tool name as the provider calls it.
        name: String,
        /// What it uses, for summaries that do not depend on the provider.
        kind: ToolKind,
        /// One line describing what it is doing.
        summary: String,
    },
    /// How many tokens the model read on its latest request: what the
    /// conversation weighs now. A turn may make many requests, so this
    /// differs from the turn's total input, and it drops when the provider
    /// compacts the conversation.
    ContextSize {
        /// Tokens in the context.
        tokens: u64,
    },
    /// A tool finished.
    ToolFinished {
        /// The tool call that finished.
        id: ToolCallId,
        /// Whether it succeeded.
        success: bool,
    },
    /// Text of a tool call, such as what it printed or the instructions a
    /// skill loaded. A later one replaces an earlier one. It is not part of
    /// the conversation: it is shown only when the user asks, kept short by
    /// the driver, and not stored in the history.
    ToolDetail {
        /// The tool call it belongs to.
        id: ToolCallId,
        /// The text, in Markdown.
        text: String,
    },
    /// The agent is paused until the user answers.
    PermissionRequested {
        /// What it wants to do.
        request: PermissionRequest,
    },
    /// A request no longer needs an answer.
    PermissionCancelled {
        /// The request that was withdrawn.
        id: PermissionId,
    },
    /// The agent asks the user something. If the request is
    /// [`blocking`](QuestionRequest::blocking) it is paused until the user replies.
    QuestionsAsked {
        /// What it asks.
        request: QuestionRequest,
    },
    /// Questions that no longer need an answer.
    QuestionsCancelled {
        /// The request that was withdrawn.
        id: QuestionId,
    },
    /// A subagent started.
    SubagentStarted {
        /// The new subagent.
        subagent: Subagent,
    },
    /// A subagent finished.
    SubagentFinished {
        /// The subagent that finished.
        id: SubagentId,
    },
    /// Tokens consumed since the previous usage event.
    Usage {
        /// The increment, not a running total.
        usage: Usage,
        /// How many tokens the model can hold at once, when the provider says so. The context
        /// in use is this turn's input.
        context_window: Option<u64>,
    },
    /// The account's usage limits as they are now. They belong to the account, not to the
    /// session that reported them.
    Limits {
        /// Every window the provider reported.
        limits: Vec<UsageLimit>,
    },
    /// The agent read these messages and is answering them. A message sent during a turn waits
    /// until the agent takes it, in the same turn or in the next one. It may name messages
    /// already reported.
    PromptsRead {
        /// The [`Prompt::id`](crate::Prompt::id) of each one.
        ids: Vec<i64>,
    },
    /// The provider failed and the CLI is trying again by itself. The turn goes on: whatever the
    /// agent does next means that it worked, and [`Failed`](Self::Failed) that it gave up.
    Retrying {
        /// What went wrong, when the CLI says it.
        reason: Option<String>,
    },
    /// Messages sent during the turn are still waiting, so another turn starts by itself when
    /// this one ends. Sent right before the turn ends.
    TurnFollows,
    /// The agent finished its turn. It waits for the next message unless
    /// [`TurnFollows`](Self::TurnFollows) came before.
    TurnCompleted,
    /// The turn failed.
    Failed {
        /// Explanation for the user.
        message: String,
    },
}
