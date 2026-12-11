//! The folders the user works in.

use std::path::{Path, PathBuf};

use kira_git::{Repository, create_project_folder};
use kira_storage::{Project, ProjectId, SessionFilter};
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

/// Forgets a project and its history. Files on disk are not touched.
#[tauri::command]
pub(super) async fn remove_project(state: State<'_, AppState>, id: ProjectId) -> CommandResult<()> {
    // Its agents must not outlive their history.
    let mut filter = SessionFilter {
        project_id: Some(id.clone()),
        ..SessionFilter::default()
    };
    loop {
        let page = state.storage.sessions(filter.clone()).await?;
        for session in page.items {
            state.sessions.stop(&session.id).await?;
        }
        let Some(next) = page.next else { break };
        filter.after = Some(next);
    }
    Ok(state.storage.remove_project(id).await?)
}
