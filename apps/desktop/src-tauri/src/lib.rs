//! Tauri shell of Kira: commands, state and wiring only. Business logic lives in `crates/`.

#![warn(missing_docs)]

#[cfg(test)]
mod bindings;
mod commands;
mod error;
#[cfg(target_os = "macos")]
mod menu;
mod quit;
mod state;

use tauri::{Manager, RunEvent, WindowEvent};

use crate::state::AppState;

/// Starts the desktop application and blocks until it exits.
///
/// # Errors
///
/// Returns an error if Tauri cannot create the window or the webview, or the
/// local database cannot be opened.
pub fn run() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let state = tauri::async_runtime::block_on(AppState::open(data_dir))
                .map_err(|error| error.message)?;
            app.manage(state);
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let reading = async {
                    kira_core::load_agent_path().await;
                    Ok::<_, error::CommandError>(())
                };
                // Fails only if the app quits meanwhile.
                let _ = handle.state::<AppState>().cancellable(reading).await;
            });
            #[cfg(target_os = "macos")]
            menu::install(app.handle())?;
            quit::on_signals(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                quit::request(window.app_handle());
            }
        })
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())?;

    // Every way of quitting ends here, including the ones that cannot be
    // stopped to ask first.
    app.run(|app, event| {
        if let RunEvent::Exit = event
            && let Some(state) = app.try_state::<AppState>()
        {
            tauri::async_runtime::block_on(state.shutdown());
        }
    });
    Ok(())
}
