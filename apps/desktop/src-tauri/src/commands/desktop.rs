//! Preferences, editors, notifications and the periodic GitHub check.

use std::{path::PathBuf, time::Duration};

use kira_git::{News, Repository, Seen, Tools};
use kira_storage::Settings;
use kira_system::Editor;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tokio::time::MissedTickBehavior;
use ts_rs::TS;

use crate::{
    error::{CommandResult, ErrorCode},
    state::{AppState, lock},
};

const GITHUB_CHECK_EVERY: Duration = Duration::from_secs(60);

#[tauri::command]
pub(super) async fn get_settings(state: State<'_, AppState>) -> CommandResult<Settings> {
    Ok(state.storage.settings().await?)
}

#[tauri::command]
pub(super) async fn save_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> CommandResult<()> {
    Ok(state.storage.save_settings(settings).await?)
}

#[tauri::command]
pub(super) async fn list_editors() -> CommandResult<Vec<Editor>> {
    Ok(kira_system::editors())
}

/// An agent CLI Kira works with, and whether it can be used.
#[derive(Serialize, TS)]
pub(crate) struct AgentCli {
    /// Provider id, as stored with sessions.
    id: String,
    /// Name to show.
    name: String,
    /// Its executable is on this computer.
    installed: bool,
}

/// Every agent CLI Kira works with and whether it is installed. None is run.
#[tauri::command]
pub(super) async fn agent_clis(state: State<'_, AppState>) -> CommandResult<Vec<AgentCli>> {
    let clis = state
        .drivers
        .iter()
        .map(|driver| AgentCli {
            id: driver.id().as_str().to_owned(),
            name: driver.name(),
            installed: driver.is_installed(),
        })
        .collect();
    Ok(clis)
}

/// Whether `git` and `gh` are installed, and `gh` signed in. Kira never
/// installs them or signs in.
#[tauri::command]
pub(super) async fn developer_tools() -> CommandResult<Tools> {
    Ok(kira_git::tools().await)
}

#[tauri::command]
pub(super) async fn open_in_editor(editor: String, dir: PathBuf) -> CommandResult<()> {
    Ok(kira_system::open_in_editor(&editor, &dir)?)
}

/// Opens a link of the agent's text in the system browser.
#[tauri::command]
pub(super) async fn open_link(url: String) -> CommandResult<()> {
    Ok(kira_system::open_link(&url)?)
}

#[tauri::command]
pub(super) async fn open_notification_settings() -> CommandResult<()> {
    Ok(kira_system::open_notification_settings()?)
}

/// Looks every minute for new issues and pull requests of the open project,
/// and for the user's pull requests whose checks finished, unless the user
/// turned that off. Whether to notify is the UI's, following the notification
/// setting. Watching another one replaces it.
#[tauri::command]
pub(super) async fn watch_github(
    app: AppHandle,
    state: State<'_, AppState>,
    dir: PathBuf,
    channel: Channel<News>,
) -> CommandResult<()> {
    let task = tauri::async_runtime::spawn(async move {
        let mut seen = Seen::default();
        let mut ticks = tokio::time::interval(GITHUB_CHECK_EVERY);
        // After the computer sleeps, look once instead of catching up.
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            let state = app.state::<AppState>();
            let enabled = state.storage.settings().await;
            if !enabled.is_ok_and(|settings| settings.github_check) {
                continue;
            }
            let found = state
                .cancellable(async {
                    let github = Repository::open(&dir).await?.github();
                    github.news(&mut seen).await
                })
                .await;
            match found {
                Ok(news) if !news.is_empty() => {
                    if channel.send(news).is_err() {
                        break;
                    }
                }
                Err(error) if error.code == ErrorCode::Cancelled => break,
                // Offline or not on GitHub: try again later, quietly.
                _ => {}
            }
        }
    });
    if let Some(previous) = lock(&state.github_watch).replace(task) {
        previous.abort();
    }
    Ok(())
}

#[tauri::command]
pub(super) async fn unwatch_github(state: State<'_, AppState>) -> CommandResult<()> {
    if let Some(task) = lock(&state.github_watch).take() {
        task.abort();
    }
    Ok(())
}

/// The texts of the native menu, translated by the UI.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MenuLabels {
    pub(crate) about: String,
    pub(crate) hide: String,
    pub(crate) hide_others: String,
    pub(crate) show_all: String,
    pub(crate) quit: String,
    pub(crate) edit: String,
    pub(crate) undo: String,
    pub(crate) redo: String,
    pub(crate) cut: String,
    pub(crate) copy: String,
    pub(crate) paste: String,
    pub(crate) select_all: String,
    pub(crate) window: String,
    pub(crate) minimize: String,
    pub(crate) zoom: String,
    pub(crate) full_screen: String,
    pub(crate) close_window: String,
}

/// Rewrites the menu bar in the user's language. Only macOS has one.
#[tauri::command]
pub(super) async fn set_menu_labels(app: AppHandle, labels: MenuLabels) -> CommandResult<()> {
    #[cfg(target_os = "macos")]
    crate::menu::show(&app, &labels).map_err(crate::error::CommandError::other)?;
    #[cfg(not(target_os = "macos"))]
    let _ = (app, labels);
    Ok(())
}
