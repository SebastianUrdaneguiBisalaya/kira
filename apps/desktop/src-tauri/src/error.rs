//! The one error shape every command returns.

use serde::Serialize;
use ts_rs::TS;

/// What the UI can react to. Anything else is shown as it comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ErrorCode {
    NotInstalled,
    NotSignedIn,
    NotFound,
    Busy,
    UncommittedChanges,
    UnreferencedCommits,
    NameMismatch,
    /// There is no microphone, or the system does not allow using it.
    Microphone,
    /// The app is quitting, or the user cancelled.
    Cancelled,
    Other,
}

/// A failed command.
#[derive(Clone, Debug, Serialize, TS)]
pub(crate) struct CommandError {
    pub(crate) code: ErrorCode,
    pub(crate) message: String,
}

pub(crate) type CommandResult<T> = Result<T, CommandError>;

impl CommandError {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub(crate) fn other(error: impl std::fmt::Display) -> Self {
        Self::new(ErrorCode::Other, error.to_string())
    }

    pub(crate) fn not_found(what: &str) -> Self {
        Self::new(ErrorCode::NotFound, format!("{what} not found"))
    }
}

impl From<kira_core::Error> for CommandError {
    fn from(error: kira_core::Error) -> Self {
        let code = match error {
            kira_core::Error::NotInstalled { .. } => ErrorCode::NotInstalled,
            kira_core::Error::NotAuthenticated { .. } => ErrorCode::NotSignedIn,
            _ => ErrorCode::Other,
        };
        Self::new(code, error.to_string())
    }
}

impl From<kira_storage::Error> for CommandError {
    fn from(error: kira_storage::Error) -> Self {
        let code = match error {
            kira_storage::Error::NotFound => ErrorCode::NotFound,
            _ => ErrorCode::Other,
        };
        Self::new(code, error.to_string())
    }
}

impl From<kira_sessions::Error> for CommandError {
    fn from(error: kira_sessions::Error) -> Self {
        match error {
            kira_sessions::Error::Agent(error) => error.into(),
            kira_sessions::Error::Storage(error) => error.into(),
            kira_sessions::Error::Git(error) => error.into(),
            kira_sessions::Error::Busy => Self::new(ErrorCode::Busy, error.to_string()),
            kira_sessions::Error::ShuttingDown => {
                Self::new(ErrorCode::Cancelled, error.to_string())
            }
            _ => Self::other(error),
        }
    }
}

impl From<kira_git::Error> for CommandError {
    fn from(error: kira_git::Error) -> Self {
        use kira_git::Error;
        let code = match error {
            Error::NotInstalled(_) => ErrorCode::NotInstalled,
            Error::NotSignedIn => ErrorCode::NotSignedIn,
            Error::UncommittedChanges => ErrorCode::UncommittedChanges,
            Error::UnreferencedCommits => ErrorCode::UnreferencedCommits,
            Error::NameMismatch(_) => ErrorCode::NameMismatch,
            _ => ErrorCode::Other,
        };
        Self::new(code, error.to_string())
    }
}

impl From<kira_system::Error> for CommandError {
    fn from(error: kira_system::Error) -> Self {
        let code = match error {
            kira_system::Error::UnknownEditor(_) => ErrorCode::NotInstalled,
            _ => ErrorCode::Other,
        };
        Self::new(code, error.to_string())
    }
}

impl From<kira_terminal::Error> for CommandError {
    fn from(error: kira_terminal::Error) -> Self {
        Self::other(error)
    }
}

impl From<kira_voice::Error> for CommandError {
    fn from(error: kira_voice::Error) -> Self {
        use kira_voice::Error;
        let code = match error {
            Error::ModelMissing => ErrorCode::NotFound,
            Error::NoMicrophone | Error::Microphone(_) => ErrorCode::Microphone,
            _ => ErrorCode::Other,
        };
        Self::new(code, error.to_string())
    }
}
