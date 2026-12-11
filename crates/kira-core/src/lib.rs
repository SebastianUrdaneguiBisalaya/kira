//! Provider-agnostic core of Kira: the domain model and the contract every
//! agent provider implements.
//!
//! Nothing here may assume a particular provider. Adding one means writing a
//! crate that implements [`AgentDriver`], with no change to this crate.

#![warn(missing_docs)]

mod driver;
mod error;
mod event;
#[cfg(any(test, feature = "test-util"))]
pub mod fake;
mod id;
mod model;
mod page;
mod permission;
mod session;
mod usage;

pub use driver::{AgentDriver, AgentSession, DriverFuture, EVENT_BUFFER, SessionHandle};
pub use error::{Error, Result};
pub use event::{AgentEvent, Message, Role, Subagent};
pub use id::{ModelId, PermissionId, ProviderId, ResumeToken, SessionId, SubagentId, ToolCallId};
pub use model::{Capabilities, Model};
pub use page::{MAX_PAGE, Page, page_size};
pub use permission::{PermissionDecision, PermissionRequest};
pub use session::{PermissionMode, SessionConfig, SessionState};
pub use usage::Usage;
