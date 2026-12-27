//! How the agents were used.

use kira_storage::{Activity, Statistics, StatisticsRange};
use tauri::State;

use crate::{error::CommandResult, state::AppState};

#[tauri::command]
pub(super) async fn statistics(
    state: State<'_, AppState>,
    range: StatisticsRange,
) -> CommandResult<Statistics> {
    Ok(state.storage.statistics(range).await?)
}

#[tauri::command]
pub(super) async fn activity(state: State<'_, AppState>) -> CommandResult<Activity> {
    Ok(state.storage.activity().await?)
}
