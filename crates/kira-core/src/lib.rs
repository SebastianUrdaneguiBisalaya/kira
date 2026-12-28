//! Provider-agnostic core of Kira: the domain model and the contract every
//! agent provider implements.
//!
//! Nothing here may assume a particular provider. Adding one means writing a
//! crate that implements [`AgentDriver`], with no change to this crate.

#![warn(missing_docs)]

mod agent_path;
mod base64;
mod command;
mod console;
mod date;
mod dictation;
mod driver;
mod error;
mod event;
#[cfg(any(test, feature = "test-util"))]
pub mod fake;
mod id;
mod locate;
mod model;
mod page;
mod permission;
mod process;
mod prompt;
mod question;
mod session;
mod tool;
#[cfg(unix)]
mod tracking;
mod usage;

pub use agent_path::load_agent_path;
pub use command::SlashCommand;
pub use console::hide_console;
pub use date::epoch_millis;
pub use dictation::{DictationLanguage, DictationModel};
pub use driver::{AgentDriver, AgentSession, DriverFuture, EVENT_BUFFER, SessionHandle};
pub use error::{Error, Result};
pub use event::{AgentEvent, Message, Role, Subagent, UsageLimit};
pub use id::{
    ModelId, PermissionId, ProviderId, QuestionId, ResumeToken, SessionId, SubagentId, ToolCallId,
};
pub use locate::find_program;
pub use model::{Capabilities, Model};
pub use page::{MAX_PAGE, Page, page_size};
pub use permission::{PermissionDecision, PermissionRequest};
pub use process::{EXIT_GRACE, ProcessTree, agent_command, tail};
pub use prompt::{Image, ImageType, MAX_IMAGE_BYTES, MAX_IMAGES, Prompt};
pub use question::{Question, QuestionOption, QuestionReply, QuestionRequest};
pub use session::{Effort, PermissionMode, SessionConfig, SessionState, TOOL_SERVER, ToolServer};
pub use tool::{ExtensionUse, ToolKind};
pub use usage::Usage;
