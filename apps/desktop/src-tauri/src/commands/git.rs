//! Git in a project folder or worktree.

use std::path::PathBuf;

use kira_git::{
    Branch, Diff, FileChange, Removal, Repository, Selection, Status, UploadPreview, Worktree,
};
use tauri::State;

use crate::{error::CommandResult, state::AppState};

/// Opens the repository at `dir` and runs `work` on it.
async fn with_repository<T>(
    state: &AppState,
    dir: PathBuf,
    work: impl AsyncFnOnce(Repository) -> kira_git::Result<T>,
) -> CommandResult<T> {
    state
        .cancellable(async { work(Repository::open(&dir).await?).await })
        .await
}

#[tauri::command]
pub(super) async fn git_init(state: State<'_, AppState>, dir: PathBuf) -> CommandResult<()> {
    state.cancellable(Repository::init(&dir)).await?;
    Ok(())
}

#[tauri::command]
pub(super) async fn git_status(state: State<'_, AppState>, dir: PathBuf) -> CommandResult<Status> {
    with_repository(&state, dir, async |repository| repository.status().await).await
}

#[tauri::command]
pub(super) async fn git_diff(
    state: State<'_, AppState>,
    dir: PathBuf,
    change: FileChange,
) -> CommandResult<Diff> {
    with_repository(&state, dir, async |repository| {
        repository.diff(&change).await
    })
    .await
}

#[tauri::command]
pub(super) async fn git_commit(
    state: State<'_, AppState>,
    dir: PathBuf,
    message: String,
    selection: Selection,
) -> CommandResult<String> {
    with_repository(&state, dir, async |repository| {
        repository.commit(&message, &selection).await
    })
    .await
}

#[tauri::command]
pub(super) async fn git_branches(
    state: State<'_, AppState>,
    dir: PathBuf,
) -> CommandResult<Vec<Branch>> {
    with_repository(&state, dir, async |repository| repository.branches().await).await
}

#[tauri::command]
pub(super) async fn git_create_branch(
    state: State<'_, AppState>,
    dir: PathBuf,
    name: String,
) -> CommandResult<()> {
    with_repository(&state, dir, async |repository| {
        repository.create_branch(&name).await
    })
    .await
}

#[tauri::command]
pub(super) async fn git_worktrees(
    state: State<'_, AppState>,
    dir: PathBuf,
) -> CommandResult<Vec<Worktree>> {
    with_repository(&state, dir, async |repository| repository.worktrees().await).await
}

/// `Removal::DiscardChanges` must only be sent after the user confirmed it.
#[tauri::command]
pub(super) async fn git_remove_worktree(
    state: State<'_, AppState>,
    dir: PathBuf,
    path: PathBuf,
    removal: Removal,
) -> CommandResult<()> {
    with_repository(&state, dir, async |repository| {
        repository.remove_worktree(&path, removal).await
    })
    .await
}

#[tauri::command]
pub(super) async fn git_upload_preview(
    state: State<'_, AppState>,
    dir: PathBuf,
) -> CommandResult<UploadPreview> {
    with_repository(&state, dir, async |repository| {
        repository.upload_preview().await
    })
    .await
}

#[tauri::command]
pub(super) async fn git_publish(state: State<'_, AppState>, dir: PathBuf) -> CommandResult<()> {
    with_repository(&state, dir, async |repository| repository.publish().await).await
}
