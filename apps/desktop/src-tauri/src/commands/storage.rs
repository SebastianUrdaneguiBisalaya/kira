//! What Kira keeps on disk.

use kira_git::Removal;
use tauri::State;

use crate::{error::CommandResult, state::AppState};

/// Bytes the database takes.
#[tauri::command]
pub(super) async fn database_size(state: State<'_, AppState>) -> CommandResult<u64> {
    Ok(state.storage.size().await?)
}

#[tauri::command]
pub(super) async fn delete_statistics(state: State<'_, AppState>) -> CommandResult<()> {
    Ok(state.storage.delete_statistics().await?)
}

/// Deletes the projects, their sessions and the statistics. `Removal::DiscardChanges` must only be
/// sent after the user confirmed that uncommitted work can be lost.
#[tauri::command]
pub(super) async fn delete_all_data(
    state: State<'_, AppState>,
    removal: Removal,
) -> CommandResult<()> {
    Ok(state.sessions.delete_all_data(removal).await?)
}
