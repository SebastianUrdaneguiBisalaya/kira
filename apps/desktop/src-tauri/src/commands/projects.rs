//! The folders the user works in.

use std::path::{Path, PathBuf};

use kira_git::{Removal, Repository, create_project_folder};
use kira_sessions::LeftoverWorktree;
use kira_storage::{Project, ProjectId};
use tauri::State;

use crate::{
    error::{CommandError, CommandResult},
    state::AppState,
};

/// Adds a folder, named after itself.
pub(super) async fn add(state: &AppState, path: PathBuf) -> CommandResult<Project> {
    if !path.is_absolute() || !path.is_dir() {
        return Err(CommandError::other("choose an existing folder"));
    }
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned();
    Ok(state.storage.add_project(name, path).await?)
}

#[tauri::command]
pub(super) async fn list_projects(state: State<'_, AppState>) -> CommandResult<Vec<Project>> {
    Ok(state.storage.projects().await?)
}

/// The projects whose folder is still there. The others are only hidden: their history is kept, and
/// they come back with their folder, such as one on a drive that was unplugged.
#[tauri::command]
pub(super) async fn list_available_projects(
    state: State<'_, AppState>,
) -> CommandResult<Vec<Project>> {
    let mut projects = state.storage.projects().await?;
    tauri::async_runtime::spawn_blocking(move || {
        projects.retain(|project| project.path.is_dir());
        projects
    })
    .await
    .map_err(|error| CommandError::other(error.to_string()))
}

#[tauri::command]
pub(super) async fn add_project(
    state: State<'_, AppState>,
    path: PathBuf,
) -> CommandResult<Project> {
    add(&state, path).await
}

/// Creates a new folder inside `parent` and adds it, with git if asked.
#[tauri::command]
pub(super) async fn create_project(
    state: State<'_, AppState>,
    parent: PathBuf,
    name: String,
    init_git: bool,
) -> CommandResult<Project> {
    let path = create_project_folder(Path::new(&parent), &name)?;
    if init_git {
        state.cancellable(Repository::init(&path)).await?;
    }
    add(&state, path).await
}

/// Forgets a project, its history and the worktrees of its sessions. The project folder is not
/// touched. `Removal::DiscardChanges` must only be sent after the user confirmed it.
#[tauri::command]
pub(super) async fn remove_project(
    state: State<'_, AppState>,
    id: ProjectId,
    removal: Removal,
) -> CommandResult<()> {
    Ok(state.sessions.remove_project(&id, removal).await?)
}

/// The worktrees Kira created that no session uses anymore.
#[tauri::command]
pub(super) async fn leftover_worktrees(
    state: State<'_, AppState>,
) -> CommandResult<Vec<LeftoverWorktree>> {
    let root = state.worktrees_dir();
    state
        .cancellable(state.sessions.leftover_worktrees(&root))
        .await
}

/// `Removal::DiscardChanges` must only be sent after the user confirmed it.
#[tauri::command]
pub(super) async fn remove_leftover_worktree(
    state: State<'_, AppState>,
    path: PathBuf,
    removal: Removal,
) -> CommandResult<()> {
    let root = state.worktrees_dir();
    Ok(state
        .sessions
        .remove_leftover_worktree(&root, &path, removal)
        .await?)
}
