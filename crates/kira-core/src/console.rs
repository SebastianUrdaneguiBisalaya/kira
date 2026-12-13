//! Starting programs without a console window.

use std::process::Command;

/// Keeps Windows from opening a console window for `command`. Does nothing on other systems.
///
/// Kira has no console of its own, so Windows would open one for each console program it starts.
/// Every program Kira starts goes through here, except the ones in a terminal, which have a PTY.
/// What the program starts in turn shares its hidden console.
pub fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}
