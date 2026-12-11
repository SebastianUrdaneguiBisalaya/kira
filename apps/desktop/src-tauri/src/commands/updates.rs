//! Updating Kira from its GitHub releases. Nothing happens unless the user
//! asks, and only files signed with Kira's key are installed.

use serde::Serialize;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_updater::UpdaterExt;
use ts_rs::TS;

use crate::{
    error::{CommandError, CommandResult, ErrorCode},
    state::{AppState, lock},
};

/// A newer version that can be installed.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AvailableUpdate {
    version: String,
    current_version: String,
    /// What changed, in Markdown.
    notes: Option<String>,
}

/// How much of an update has arrived.
#[derive(Clone, Copy, Debug, Serialize, TS)]
pub(crate) struct DownloadProgress {
    downloaded: u64,
    /// Unknown if the server does not say.
    total: Option<u64>,
}

/// Looks for a newer version. `None` means Kira is up to date.
#[tauri::command]
pub(super) async fn check_for_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<AvailableUpdate>> {
    let handle = app.clone();
    let updater = app
        .updater_builder()
        // Windows closes the app to run the installer: stop everything first.
        .on_before_exit(move || {
            tauri::async_runtime::block_on(handle.state::<AppState>().shutdown());
        })
        .build()
        .map_err(CommandError::other)?;
    let update = state
        .cancellable(async { updater.check().await.map_err(CommandError::other) })
        .await?;
    let available = update.as_ref().map(|update| AvailableUpdate {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        notes: update.body.clone(),
    });
    *lock(&state.update) = update;
    Ok(available)
}

/// Downloads the version found by the last check, installs it and restarts.
/// Refused while sessions are working.
#[tauri::command]
pub(super) async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    progress: Channel<DownloadProgress>,
) -> CommandResult<()> {
    let update = lock(&state.update)
        .clone()
        .ok_or_else(|| CommandError::not_found("update"))?;
    ensure_idle(&state)?;

    let mut downloaded = 0;
    let package = state
        .cancellable(async {
            update
                .download(
                    |chunk, total| {
                        downloaded += chunk as u64;
                        // Losing a progress report changes nothing.
                        let _ = progress.send(DownloadProgress { downloaded, total });
                    },
                    || {},
                )
                .await
                .map_err(CommandError::other)
        })
        .await?;

    // One may have started during the download.
    ensure_idle(&state)?;
    tauri::async_runtime::spawn_blocking(move || update.install(package))
        .await
        .map_err(CommandError::other)?
        .map_err(CommandError::other)?;
    app.restart()
}

fn ensure_idle(state: &AppState) -> CommandResult<()> {
    match state.sessions.active_sessions() {
        0 => Ok(()),
        _ => Err(CommandError::new(
            ErrorCode::Busy,
            "stop the working sessions before updating",
        )),
    }
}
