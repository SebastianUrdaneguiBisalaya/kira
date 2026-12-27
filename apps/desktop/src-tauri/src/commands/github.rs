//! GitHub, for a local project or any repository of the account.

use std::path::PathBuf;

use kira_core::Page;
use kira_git::{
    Contributions, Feedback, Filter, GitHub, GitHubAccount, Issue, IssueDetail, ItemKind, Log,
    MergeMethod, NewPullRequest, NewRepository, Profile, PullRequest, PullRequestDetail,
    RemoteRepository, Repository, Rerun, RunDetail, Visibility, WorkflowRun,
};
use kira_storage::Project;
use serde::Deserialize;
use tauri::{State, ipc::Response};
use ts_rs::TS;

use crate::{error::CommandResult, state::AppState};

/// Which repository a command is about.
#[derive(Debug, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum GitHubTarget {
    /// The one behind a local folder.
    Folder { path: PathBuf },
    /// Any other, as `owner/name`.
    Remote { name: String },
}

/// Finds the repository and runs `work` on it.
async fn with_github<T>(
    state: &AppState,
    target: GitHubTarget,
    work: impl AsyncFnOnce(GitHub) -> kira_git::Result<T>,
) -> CommandResult<T> {
    state
        .cancellable(async {
            let github = match target {
                GitHubTarget::Folder { path } => Repository::open(&path).await?.github(),
                GitHubTarget::Remote { name } => GitHubAccount::new().repository(&name)?,
            };
            work(github).await
        })
        .await
}

#[tauri::command]
pub(super) async fn github_check(
    state: State<'_, AppState>,
    target: GitHubTarget,
) -> CommandResult<()> {
    with_github(&state, target, async |github| github.check().await).await
}

#[tauri::command]
pub(super) async fn github_full_name(
    state: State<'_, AppState>,
    target: GitHubTarget,
) -> CommandResult<String> {
    with_github(&state, target, async |github| github.full_name().await).await
}

#[tauri::command]
pub(super) async fn github_repositories(
    state: State<'_, AppState>,
    search: String,
    after: Option<String>,
    limit: u32,
) -> CommandResult<Page<RemoteRepository, String>> {
    let account = GitHubAccount::new();
    state
        .cancellable(account.repositories(&search, after.as_deref(), limit))
        .await
}

/// The signed-in user's profile.
#[tauri::command]
pub(super) async fn github_profile(state: State<'_, AppState>) -> CommandResult<Profile> {
    state.cancellable(GitHubAccount::new().profile()).await
}

/// The signed-in user's profile picture, as raw image bytes.
#[tauri::command]
pub(super) async fn github_avatar(state: State<'_, AppState>) -> CommandResult<Response> {
    let bytes = state.cancellable(GitHubAccount::new().avatar()).await?;
    Ok(Response::new(bytes))
}

/// The picture of an organization, as raw image bytes. Empty for a personal account or one
/// without a picture of its own.
#[tauri::command]
pub(super) async fn github_organization_picture(
    state: State<'_, AppState>,
    owner: String,
) -> CommandResult<Response> {
    let account = GitHubAccount::new();
    let picture = state
        .cancellable(account.organization_picture(&owner))
        .await?;
    Ok(Response::new(picture.unwrap_or_default()))
}

/// The signed-in user's contributions of the last year.
#[tauri::command]
pub(super) async fn github_contributions(
    state: State<'_, AppState>,
) -> CommandResult<Contributions> {
    state
        .cancellable(GitHubAccount::new().contributions())
        .await
}

/// Clones into a new folder inside `parent` and adds it as a project.
#[tauri::command]
pub(super) async fn github_clone(
    state: State<'_, AppState>,
    name: String,
    parent: PathBuf,
) -> CommandResult<Project> {
    let account = GitHubAccount::new();
    let cloned = state
        .cancellable(account.clone_repository(&name, &parent))
        .await?;
    super::projects::add(&state, cloned.root().to_path_buf()).await
}

#[tauri::command]
pub(super) async fn github_create_repository(
    state: State<'_, AppState>,
    dir: PathBuf,
    name: String,
    visibility: Visibility,
    connect: bool,
) -> CommandResult<NewRepository> {
    with_github(&state, GitHubTarget::Folder { path: dir }, async |github| {
        github.create_repository(&name, visibility, connect).await
    })
    .await
}

/// Only after the user typed the repository's name to confirm.
#[tauri::command]
pub(super) async fn github_delete_repository(
    state: State<'_, AppState>,
    target: GitHubTarget,
    typed_name: String,
) -> CommandResult<()> {
    with_github(&state, target, async |github| {
        github.delete_repository(&typed_name).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_issues(
    state: State<'_, AppState>,
    target: GitHubTarget,
    filter: Filter,
    after: Option<u32>,
    limit: u32,
) -> CommandResult<Page<Issue, u32>> {
    with_github(&state, target, async |github| {
        github.issues(filter, after, limit).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_issue(
    state: State<'_, AppState>,
    target: GitHubTarget,
    number: u64,
) -> CommandResult<IssueDetail> {
    with_github(&state, target, async |github| github.issue(number).await).await
}

#[tauri::command]
pub(super) async fn github_create_issue(
    state: State<'_, AppState>,
    target: GitHubTarget,
    title: String,
    body: String,
) -> CommandResult<u64> {
    with_github(&state, target, async |github| {
        github.create_issue(&title, &body).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_edit_issue(
    state: State<'_, AppState>,
    target: GitHubTarget,
    number: u64,
    title: Option<String>,
    body: Option<String>,
) -> CommandResult<()> {
    with_github(&state, target, async |github| {
        github
            .edit_issue(number, title.as_deref(), body.as_deref())
            .await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_pull_requests(
    state: State<'_, AppState>,
    target: GitHubTarget,
    filter: Filter,
    after: Option<u32>,
    limit: u32,
) -> CommandResult<Page<PullRequest, u32>> {
    with_github(&state, target, async |github| {
        github.pull_requests(filter, after, limit).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_pull_request(
    state: State<'_, AppState>,
    target: GitHubTarget,
    number: u64,
) -> CommandResult<PullRequestDetail> {
    with_github(&state, target, async |github| {
        github.pull_request(number).await
    })
    .await
}

/// What a pull request asks to fix: its failed checks and its comments.
#[tauri::command]
pub(super) async fn github_feedback(
    state: State<'_, AppState>,
    target: GitHubTarget,
    number: u64,
) -> CommandResult<Feedback> {
    with_github(&state, target, async |github| github.feedback(number).await).await
}

/// The newest pull request whose changes are on `branch`, or none.
#[tauri::command]
pub(super) async fn github_pull_request_of_branch(
    state: State<'_, AppState>,
    target: GitHubTarget,
    branch: String,
) -> CommandResult<Option<PullRequest>> {
    with_github(&state, target, async |github| {
        github.pull_request_of_branch(&branch).await
    })
    .await
}

/// Opens a pull request for a branch that is already pushed.
#[tauri::command]
pub(super) async fn github_create_pull_request(
    state: State<'_, AppState>,
    target: GitHubTarget,
    new: NewPullRequest,
) -> CommandResult<u64> {
    with_github(&state, target, async |github| {
        github.create_pull_request(&new).await
    })
    .await
}

/// Only after the user confirmed the merge.
#[tauri::command]
pub(super) async fn github_merge(
    state: State<'_, AppState>,
    target: GitHubTarget,
    number: u64,
    method: MergeMethod,
    reviewed_commit: String,
) -> CommandResult<()> {
    with_github(&state, target, async |github| {
        github.merge(number, method, &reviewed_commit).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_comment(
    state: State<'_, AppState>,
    target: GitHubTarget,
    kind: ItemKind,
    number: u64,
    body: String,
) -> CommandResult<()> {
    with_github(&state, target, async |github| {
        github.comment(kind, number, &body).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_close(
    state: State<'_, AppState>,
    target: GitHubTarget,
    kind: ItemKind,
    number: u64,
) -> CommandResult<()> {
    with_github(&state, target, async |github| {
        github.close(kind, number).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_reopen(
    state: State<'_, AppState>,
    target: GitHubTarget,
    kind: ItemKind,
    number: u64,
) -> CommandResult<()> {
    with_github(&state, target, async |github| {
        github.reopen(kind, number).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_runs(
    state: State<'_, AppState>,
    target: GitHubTarget,
    after: Option<u32>,
    limit: u32,
) -> CommandResult<Page<WorkflowRun, u32>> {
    with_github(&state, target, async |github| {
        github.runs(after, limit).await
    })
    .await
}

#[tauri::command]
pub(super) async fn github_run(
    state: State<'_, AppState>,
    target: GitHubTarget,
    id: u64,
) -> CommandResult<RunDetail> {
    with_github(&state, target, async |github| github.run(id).await).await
}

#[tauri::command]
pub(super) async fn github_failed_log(
    state: State<'_, AppState>,
    target: GitHubTarget,
    id: u64,
) -> CommandResult<Log> {
    with_github(&state, target, async |github| github.failed_log(id).await).await
}

#[tauri::command]
pub(super) async fn github_rerun(
    state: State<'_, AppState>,
    target: GitHubTarget,
    id: u64,
    jobs: Rerun,
) -> CommandResult<()> {
    with_github(&state, target, async |github| github.rerun(id, jobs).await).await
}

#[tauri::command]
pub(super) async fn github_cancel_run(
    state: State<'_, AppState>,
    target: GitHubTarget,
    id: u64,
) -> CommandResult<()> {
    with_github(&state, target, async |github| github.cancel_run(id).await).await
}
