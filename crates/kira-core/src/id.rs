//! Typed identifiers, so that one kind of id cannot be passed as another.

use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ts_rs::TS,
        )]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Wraps a raw identifier.
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Returns the raw identifier.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id!(
    /// A Kira session.
    SessionId
);
id!(
    /// An agent provider, such as the one a driver implements.
    ProviderId
);
id!(
    /// A model, in the provider's own naming.
    ModelId
);
id!(
    /// Opaque value a provider needs to continue an earlier conversation.
    ResumeToken
);
id!(
    /// A subagent spawned by a session's agent.
    SubagentId
);
id!(
    /// A single tool invocation by the agent.
    ToolCallId
);
id!(
    /// A pending request for the user's approval.
    PermissionId
);
id!(
    /// Pending questions for the user.
    QuestionId
);
