//! Errors shared by all drivers.

use crate::{ModelId, PermissionMode, ProviderId};

/// Result of a core or driver operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why an agent operation failed. Messages are shown to the user and must
/// never contain credentials.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The provider's CLI was not found on this machine.
    #[error("`{program}` is not installed or not in PATH")]
    NotInstalled {
        /// Name of the missing executable.
        program: String,
    },

    /// The provider's CLI has no signed-in account.
    #[error("not signed in to {provider}; sign in with its own CLI")]
    NotAuthenticated {
        /// Provider that rejected the request.
        provider: ProviderId,
    },

    /// The provider does not offer the requested model.
    #[error("unknown model `{0}`")]
    UnknownModel(ModelId),

    /// The provider does not support the requested permission mode.
    #[error("permission mode {0:?} is not supported by this provider")]
    UnsupportedPermissionMode(PermissionMode),

    /// The provider does not support the requested effort.
    #[error("this provider does not support that effort")]
    UnsupportedEffort,

    /// The provider cannot continue earlier conversations.
    #[error("this provider cannot resume sessions")]
    ResumeUnsupported,

    /// The file is not an image the agent can read.
    #[error("only PNG, JPEG, GIF and WebP images are supported")]
    UnsupportedImage,

    /// The image exceeds [`MAX_IMAGE_BYTES`](crate::MAX_IMAGE_BYTES).
    #[error("the image is larger than 5 MB")]
    ImageTooLarge,

    /// More than [`MAX_IMAGES`](crate::MAX_IMAGES) in one message.
    #[error("too many images in one message")]
    TooManyImages,

    /// The provider only accepts text.
    #[error("this provider does not accept images")]
    ImagesUnsupported,

    /// The request was already answered, withdrawn, or never existed.
    #[error("this permission request is no longer pending")]
    UnknownPermissionRequest,

    /// The questions were already answered, withdrawn, or never existed.
    #[error("these questions are no longer pending")]
    UnknownQuestionRequest,

    /// The answers do not match the questions.
    #[error("the answers do not match the questions")]
    InvalidAnswers,

    /// The provider cannot stop one subagent.
    #[error("this provider cannot stop a single subagent")]
    StopSubagentUnsupported,

    /// The session was stopped or its process exited.
    #[error("the session is closed")]
    SessionClosed,

    /// The provider did not answer in time.
    #[error("the agent did not respond in time")]
    Timeout,

    /// The provider sent something the driver cannot understand.
    #[error("unexpected response from the agent: {0}")]
    Protocol(String),

    /// Talking to the provider's process failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
