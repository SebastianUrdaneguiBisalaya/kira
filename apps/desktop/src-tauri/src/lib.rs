//! Tauri shell of Kira: commands, state and wiring only. Business logic lives in `crates/`.

#![warn(missing_docs)]

/// Starts the desktop application and blocks until it exits.
///
/// # Errors
///
/// Returns an error if Tauri cannot create the window or the webview.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default().run(tauri::generate_context!())
}
