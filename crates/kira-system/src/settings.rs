//! The system's own settings pages.

use crate::Result;

/// Opens where the user allows or blocks notifications. Only the system can
/// change that permission.
///
/// # Errors
///
/// [`Error::Unsupported`](crate::Error::Unsupported) on Linux, where every
/// desktop does it differently.
pub fn open_notification_settings() -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let mut command = std::process::Command::new("open");
        command.arg("x-apple.systempreferences:com.apple.Notifications-Settings.extension");
        crate::launch(command)
    }
    #[cfg(windows)]
    {
        let mut command = std::process::Command::new("explorer");
        command.arg("ms-settings:notifications");
        crate::launch(command)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Err(crate::Error::Unsupported)
    }
}
