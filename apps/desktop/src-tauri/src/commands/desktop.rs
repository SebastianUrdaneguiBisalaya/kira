//! Preferences, editors, notifications and the periodic GitHub check.

use std::{path::PathBuf, time::Duration};

use kira_git::{News, Repository, Seen};
use kira_storage::Settings;
use kira_system::Editor;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tokio::time::MissedTickBehavior;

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

#[tauri::command]
pub(super) async fn open_in_editor(editor: String, dir: PathBuf) -> CommandResult<()> {
    Ok(kira_system::open_in_editor(&editor, &dir)?)
}

#[tauri::command]
pub(super) async fn open_notification_settings() -> CommandResult<()> {
    Ok(kira_system::open_notification_settings()?)
}

/// Looks every minute for new issues and pull requests of the open project,
/// unless the user turned that off. Watching another one replaces it.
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
