//! Opening things outside Kira: the user's editor, links and the system settings;
//! and finding the agent CLIs installed.
//!
//! What is opened belongs to the user, so it keeps running when Kira quits.

#![warn(missing_docs)]

mod agents;
mod editor;
mod link;
mod settings;

use std::{
    path::PathBuf,
    process::{Command, Stdio},
    thread,
};

pub use agents::{AgentCli, agent_clis};
pub use editor::{Editor, editors, open_in_editor};
pub use link::open_link;
pub use settings::open_notification_settings;

/// Result of opening something.
pub type Result<T> = std::result::Result<T, Error>;

/// Why something could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The editor is not one Kira knows, or is no longer installed.
    #[error("the editor `{0}` is not installed")]
    UnknownEditor(String),

    /// Editors only open existing folders.
    #[error("`{0}` is not a folder")]
    NotADirectory(PathBuf),

    /// Only `http` and `https` links are opened.
    #[error("only http and https links can be opened")]
    NotAWebLink,

    /// This system has no such settings page to open.
    #[error("open the notification settings of your system")]
    Unsupported,

    /// The program could not be started.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Starts a program and leaves it on its own.
fn launch(mut command: Command) -> Result<()> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Some editors start through a script, which would show a console.
    kira_core::hide_console(&mut command);
    // So that Ctrl+C on Kira's terminal does not reach it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn()?;
    // Collects its exit status, so it does not linger as a zombie.
    thread::Builder::new()
        .name("launched".into())
        .spawn(move || child.wait())?;
    Ok(())
}
