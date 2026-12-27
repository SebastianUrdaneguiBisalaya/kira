//! Agent sessions and what goes into their messages.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use kira_core::{
    Capabilities, Effort, Image, MAX_IMAGES, Model, ModelId, Page, PermissionDecision,
    PermissionId, PermissionMode, PermissionRequest, Prompt, ProviderId, QuestionId, QuestionReply,
    QuestionRequest, SessionId, SlashCommand, SubagentId, Usage,
};
use kira_git::{Removal, Repository};
use kira_sessions::{Answered, Overlap, Review, RunningSubagent, Workspace};
use kira_storage::{
    AgentModel, ContextUse, MessageMatch, NewSession, ProjectId, ProviderLimits, RestorePoint,
    SessionChoice, SessionCounts, SessionCursor, SessionFilter, SessionRecord, StoredMessage,
    TaskSummary, TurnExtensions, WorkingTask,
};
use serde::{Deserialize, Serialize};
use tauri::{
    State,
    ipc::{Channel, InvokeBody, Request},
};
use tokio::sync::broadcast::error::RecvError;
use ts_rs::TS;

use crate::{
    error::{CommandError, CommandResult},
    state::{AppState, Feed, Watcher, lock},
};

/// A provider and what it offers.
#[derive(Debug, Serialize, TS)]
pub(crate) struct ProviderInfo {
    id: ProviderId,
    capabilities: Capabilities,
    models: Vec<Model>,
    /// Why it cannot be used, for example because it is not installed.
    problem: Option<CommandError>,
}

/// What the user chooses when starting a session from a GitHub issue.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IssueSessionRequest {
    project_id: ProjectId,
    /// An open issue of the project.
    number: u64,
    /// `None` works where Kira suggests for a new session: the project folder,
    /// or a worktree if another session is active in the project.
    workspace: Option<Workspace>,
    /// `None` uses the saved defaults, as for a new session.
    provider: Option<ProviderId>,
    model: Option<ModelId>,
    permission_mode: Option<PermissionMode>,
}

/// A session ready to work on an issue.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IssueSession {
    session: SessionRecord,
    /// The issue, to show in the composer. It is not sent yet, so the user can
    /// edit it.
    first_message: String,
}

/// A pull request to work on, and what a new session for it would use.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PullRequestSessionRequest {
    project_id: ProjectId,
    /// An open pull request of the project.
    number: u64,
    /// `None` uses the saved defaults, as for a new session.
    provider: Option<ProviderId>,
    model: Option<ModelId>,
}

/// What the user chooses when starting a session.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewSessionRequest {
    project_id: ProjectId,
    title: String,
    /// `None` uses the default chosen in onboarding. The default model is
    /// only used with its own provider.
    provider: Option<ProviderId>,
    model: Option<ModelId>,
    permission_mode: Option<PermissionMode>,
    /// `None` leaves the provider's default.
    effort: Option<Effort>,
    /// Work in a new worktree on this new branch instead of the project folder.
    worktree_branch: Option<String>,
}

#[tauri::command]
pub(super) async fn providers(state: State<'_, AppState>) -> CommandResult<Vec<ProviderInfo>> {
    let mut providers = Vec::with_capacity(state.drivers.len());
    for driver in &state.drivers {
        let (models, problem) = match state.cancellable(driver.models()).await {
            Ok(models) => (models, None),
            Err(problem) => (Vec::new(), Some(problem)),
        };
        providers.push(ProviderInfo {
            id: driver.id(),
            capabilities: driver.capabilities(),
            models,
            problem,
        });
    }
    Ok(providers)
}

/// Commands and skills available in a folder.
#[tauri::command]
pub(super) async fn slash_commands(
    state: State<'_, AppState>,
    provider: ProviderId,
    dir: PathBuf,
) -> CommandResult<Vec<SlashCommand>> {
    let driver = state.driver(&provider)?;
    state.cancellable(driver.commands(&dir)).await
}

/// Files to mention in a message.
#[tauri::command]
pub(super) async fn search_files(
    state: State<'_, AppState>,
    dir: PathBuf,
    query: String,
    limit: u32,
) -> CommandResult<Vec<String>> {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    state
        .cancellable(kira_git::search_files(&dir, &query, limit))
        .await
}

/// Reads the branch of one folder again; a change is announced to the watcher.
#[tauri::command]
pub(super) async fn refresh_branch(state: State<'_, AppState>, dir: PathBuf) -> CommandResult<()> {
    state.cancellable(state.sessions.refresh_branch(&dir)).await
}

/// Reads the branch of every session's folder again; changes are announced to the watcher.
#[tauri::command]
pub(super) async fn refresh_branches(state: State<'_, AppState>) -> CommandResult<()> {
    state.cancellable(state.sessions.refresh_branches()).await
}

/// Streams changes of every session until the UI subscribes again.
#[tauri::command]
pub(super) async fn watch_sessions(
    state: State<'_, AppState>,
    channel: Channel<Feed>,
) -> CommandResult<()> {
    let mut updates = state.sessions.subscribe();
    let output = channel.clone();
    let task = tauri::async_runtime::spawn(async move {
        loop {
            let message = match updates.recv().await {
                Ok(update) => Feed::Update { update },
                Err(RecvError::Lagged(_)) => Feed::Missed,
                Err(RecvError::Closed) => break,
            };
            if output.send(message).is_err() {
                break;
            }
        }
    });
    if let Some(previous) = lock(&state.watcher).replace(Watcher { channel, task }) {
        previous.task.abort();
    }
    Ok(())
}

#[tauri::command]
pub(super) async fn list_sessions(
    state: State<'_, AppState>,
    filter: SessionFilter,
) -> CommandResult<Page<SessionRecord, SessionCursor>> {
    Ok(state.storage.sessions(filter).await?)
}

#[tauri::command]
pub(super) async fn session_counts(
    state: State<'_, AppState>,
    project: Option<ProjectId>,
) -> CommandResult<SessionCounts> {
    Ok(state.storage.session_counts(project).await?)
}

/// The tasks that agents are doing now for the agents of the sessions.
#[tauri::command]
pub(super) async fn working_tasks(state: State<'_, AppState>) -> CommandResult<Vec<WorkingTask>> {
    Ok(state.storage.working_tasks().await?)
}

#[tauri::command]
pub(super) async fn get_session(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<SessionRecord> {
    Ok(state.storage.session(id).await?)
}

#[tauri::command]
pub(super) async fn create_session(
    state: State<'_, AppState>,
    request: NewSessionRequest,
) -> CommandResult<SessionRecord> {
    let project = state.project(&request.project_id).await?;
    // Checks the provider before creating a worktree for it.
    let choice = session_choice(
        &state,
        request.provider,
        request.model,
        request.permission_mode,
        request.effort,
    )
    .await?;

    let mut worktree = None;
    let (working_dir, branch) = match &request.worktree_branch {
        Some(branch) => {
            let repository = state.cancellable(Repository::open(&project.path)).await?;
            let path = worktree_path(&state, &project.id, branch);
            state
                .cancellable(repository.add_worktree(&path, branch))
                .await?;
            worktree = Some((repository, path.clone()));
            (path, Some(branch.clone()))
        }
        // A folder that is not a git repository has no branch.
        None => {
            let branch = match Repository::open(&project.path).await {
                Ok(repository) => state.cancellable(repository.status()).await?.branch,
                Err(_) => None,
            };
            (project.path, branch)
        }
    };

    let created = state
        .sessions
        .create(NewSession {
            project_id: request.project_id,
            title: request.title,
            provider: choice.provider,
            model: choice.model,
            permission_mode: choice.permission_mode,
            effort: choice.effort,
            working_dir,
            branch,
        })
        .await;
    if created.is_err()
        && let Some((repository, path)) = worktree
    {
        // Nothing has worked in it yet.
        let _ = repository.remove_worktree(&path, Removal::Safe).await;
    }
    Ok(created?)
}

/// What the user chose, completed with the saved defaults. A saved effort the
/// model does not accept is left out rather than failing the session.
///
/// # Errors
///
/// Fails without a model to use, or when the provider is unknown or turned off.
async fn session_choice(
    state: &AppState,
    provider: Option<ProviderId>,
    model: Option<ModelId>,
    permission_mode: Option<PermissionMode>,
    effort: Option<Effort>,
) -> CommandResult<SessionChoice> {
    let settings = state.storage.settings().await?;
    let mut choice = settings
        .session_choice(provider, model, permission_mode, effort)
        .ok_or_else(|| CommandError::other("choose a model for the session"))?;
    if settings.disabled_agents.contains(&choice.provider) {
        return Err(CommandError::other("the agent is turned off"));
    }
    let driver = state.driver(&choice.provider)?;
    if effort.is_none()
        && let Some(saved) = choice.effort
    {
        let models = state.cancellable(driver.models()).await?;
        let accepted = models
            .iter()
            .any(|model| model.id == choice.model && model.efforts.contains(&saved));
        choice.effort = accepted.then_some(saved);
    }
    Ok(choice)
}

/// Creates a session for an open issue, in the project folder or in a new
/// worktree. The worktree's branch is named after the issue and starts at the
/// up-to-date default branch.
#[tauri::command]
pub(super) async fn start_issue_session(
    state: State<'_, AppState>,
    request: IssueSessionRequest,
) -> CommandResult<IssueSession> {
    let project = state.project(&request.project_id).await?;
    let choice = session_choice(
        &state,
        request.provider,
        request.model,
        request.permission_mode,
        None,
    )
    .await?;
    let repository = state.cancellable(Repository::open(&project.path)).await?;
    let work = state
        .cancellable(repository.github().issue_work(request.number))
        .await?;
    // Decided last, so a session that became active meanwhile counts.
    let workspace = request
        .workspace
        .unwrap_or_else(|| state.sessions.suggested_workspace(&project.id));
    let (working_dir, branch) = match workspace {
        Workspace::ProjectFolder => {
            let branch = state.cancellable(repository.status()).await?.branch;
            (project.path, branch)
        }
        Workspace::NewWorktree => {
            let path = worktree_path(&state, &project.id, &work.branch);
            state
                .cancellable(repository.add_issue_worktree(&path, &work))
                .await?;
            (path, Some(work.branch))
        }
    };

    let created = state
        .sessions
        .create(NewSession {
            project_id: request.project_id,
            title: work.title,
            provider: choice.provider,
            model: choice.model,
            permission_mode: choice.permission_mode,
            effort: choice.effort,
            working_dir: working_dir.clone(),
            branch,
        })
        .await;
    match created {
        Ok(session) => Ok(IssueSession {
            session,
            first_message: work.first_message,
        }),
        Err(error) => {
            if workspace == Workspace::NewWorktree {
                // Nothing has worked in it yet. The branch stays, with no
                // commits of its own.
                let _ = repository
                    .remove_worktree(&working_dir, Removal::Safe)
                    .await;
            }
            Err(error.into())
        }
    }
}

/// The session to fix an open pull request in: the latest one in the folder that has its branch.
/// Without one, creates it there, or in a new worktree if no folder has the branch.
#[tauri::command]
pub(super) async fn pull_request_session(
    state: State<'_, AppState>,
    request: PullRequestSessionRequest,
) -> CommandResult<SessionRecord> {
    let project = state.project(&request.project_id).await?;
    let repository = state.cancellable(Repository::open(&project.path)).await?;
    let work = state
        .cancellable(repository.github().pull_request_work(request.number))
        .await?;
    let branch = work.head_ref_name;
    let found = state.cancellable(repository.worktree_of(&branch)).await?;
    // The project may be a folder inside the repository.
    let folder = found.map(|tree| {
        if same_or_inside(&project.path, &tree.path) {
            project.path.clone()
        } else {
            tree.path
        }
    });
    if let Some(folder) = &folder
        && let Some(session) = latest_session_in(&state, &project.id, folder).await?
    {
        return Ok(session);
    }

    // Checks the provider before creating a worktree for it.
    let choice = session_choice(&state, request.provider, request.model, None, None).await?;
    let created_tree = folder.is_none();
    let working_dir = match folder {
        Some(folder) => folder,
        None => {
            let path = worktree_path(&state, &project.id, &branch);
            let commit = &work.head_commit;
            state
                .cancellable(repository.add_branch_worktree(&path, &branch, commit))
                .await?;
            path
        }
    };
    let created = state
        .sessions
        .create(NewSession {
            project_id: request.project_id,
            title: work.issue.title,
            provider: choice.provider,
            model: choice.model,
            permission_mode: choice.permission_mode,
            effort: choice.effort,
            working_dir: working_dir.clone(),
            branch: Some(branch),
        })
        .await;
    if created.is_err() && created_tree {
        // Nothing has worked in it yet. The branch stays.
        let _ = repository
            .remove_worktree(&working_dir, Removal::Safe)
            .await;
    }
    Ok(created?)
}

/// The session of a project that worked last in `folder`. Git and Kira may spell
/// the same folder differently, such as through a link.
async fn latest_session_in(
    state: &AppState,
    project: &ProjectId,
    folder: &Path,
) -> CommandResult<Option<SessionRecord>> {
    let mut latest: Option<SessionRecord> = None;
    for dir in state.storage.working_dirs().await? {
        if !(same_or_inside(&dir, folder) && same_or_inside(folder, &dir)) {
            continue;
        }
        let found = state
            .storage
            .latest_session_in(project.clone(), dir)
            .await?;
        if let Some(found) = found
            && latest
                .as_ref()
                .is_none_or(|latest| found.updated_at > latest.updated_at)
        {
            latest = Some(found);
        }
    }
    Ok(latest)
}

/// Whether `dir` is `parent` or something in it. A folder that is gone is in none.
fn same_or_inside(dir: &Path, parent: &Path) -> bool {
    match (dir.canonicalize(), parent.canonicalize()) {
        (Ok(dir), Ok(parent)) => dir.starts_with(parent),
        _ => false,
    }
}

/// Where Kira keeps the worktree of a branch.
fn worktree_path(state: &AppState, project: &ProjectId, branch: &str) -> PathBuf {
    state
        .worktrees_dir()
        .join(&project.0)
        .join(branch.replace(['/', '\\'], "-"))
}

/// The recent sessions of the project that changed the same files in another folder.
#[tauri::command]
pub(super) async fn session_overlaps(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Vec<Overlap>> {
    state.cancellable(state.sessions.overlaps(&id)).await
}

#[tauri::command]
pub(super) async fn rename_session(
    state: State<'_, AppState>,
    id: SessionId,
    title: String,
) -> CommandResult<()> {
    Ok(state.storage.rename_session(id, title).await?)
}

#[tauri::command]
pub(super) async fn generate_session_title(
    state: State<'_, AppState>,
    id: SessionId,
    message: String,
) -> CommandResult<()> {
    state
        .cancellable(state.sessions.generate_title(&id, &message))
        .await
}

#[tauri::command]
pub(super) async fn set_session_settings(
    state: State<'_, AppState>,
    id: SessionId,
    model: ModelId,
    permission_mode: PermissionMode,
    effort: Option<Effort>,
) -> CommandResult<()> {
    Ok(state
        .sessions
        .set_settings(&id, model, permission_mode, effort)
        .await?)
}

/// Deletes a session and the worktree it owns. `Removal::DiscardChanges` must only be sent after
/// the user confirmed that uncommitted work can be lost.
#[tauri::command]
pub(super) async fn delete_session(
    state: State<'_, AppState>,
    id: SessionId,
    removal: Removal,
) -> CommandResult<()> {
    Ok(state.sessions.delete(&id, removal).await?)
}

#[tauri::command]
pub(super) async fn session_messages(
    state: State<'_, AppState>,
    id: SessionId,
    before: Option<i64>,
    limit: u32,
) -> CommandResult<Page<StoredMessage, i64>> {
    Ok(state.storage.messages(id, before, limit).await?)
}

/// Sessions where a message contains `query`, each with its latest match.
#[tauri::command]
pub(super) async fn search_messages(
    state: State<'_, AppState>,
    query: String,
    after: Option<i64>,
    limit: u32,
) -> CommandResult<Page<MessageMatch, i64>> {
    Ok(state.storage.search_messages(query, after, limit).await?)
}

/// What the turns started by these messages used, for a page of history.
#[tauri::command]
pub(super) async fn session_extensions(
    state: State<'_, AppState>,
    id: SessionId,
    message_ids: Vec<i64>,
) -> CommandResult<Vec<TurnExtensions>> {
    Ok(state.storage.extensions(id, message_ids).await?)
}

/// The latest usage limits of each provider's account.
#[tauri::command]
pub(super) async fn usage_limits(state: State<'_, AppState>) -> CommandResult<Vec<ProviderLimits>> {
    Ok(state.storage.usage_limits().await?)
}

/// Asks a provider for the limits of its account, unless it was asked a moment ago.
#[tauri::command]
pub(super) async fn refresh_usage_limits(
    state: State<'_, AppState>,
    provider: ProviderId,
) -> CommandResult<()> {
    state
        .cancellable(state.sessions.refresh_usage_limits(&provider))
        .await
}

#[tauri::command]
pub(super) async fn session_usage(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Usage> {
    Ok(state.storage.session_usage(id).await?)
}

#[tauri::command]
pub(super) async fn session_context(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<ContextUse> {
    Ok(state.storage.session_context(id).await?)
}

/// Receives the bytes of an image and returns the id to send it with.
#[tauri::command]
pub(super) async fn attach_image(
    state: State<'_, AppState>,
    request: Request<'_>,
) -> CommandResult<u32> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(CommandError::other("expected the bytes of an image"));
    };
    let image = Image::new(bytes.clone())?;
    let id = state.next_id();
    let mut images = lock(&state.images);
    // Bounded: images attached and never sent are forgotten.
    while images.len() >= MAX_IMAGES {
        images.pop_front();
    }
    images.push_back((id, image));
    Ok(id)
}

/// A message with the attached images it names.
fn prompt(state: &AppState, text: String, images: &[u32]) -> CommandResult<Prompt> {
    let attached = {
        let stored = lock(&state.images);
        images
            .iter()
            .map(|wanted| {
                stored
                    .iter()
                    .find(|(image_id, _)| image_id == wanted)
                    .map(|(_, image)| image.clone())
                    .ok_or_else(|| CommandError::not_found("image"))
            })
            .collect::<CommandResult<Vec<_>>>()?
    };
    Ok(Prompt::with_images(text, attached)?)
}

/// Sends a message and returns the id the history stored it with. The agent of the session gives
/// each agent in `mentions` its task.
#[tauri::command]
pub(super) async fn send_message(
    state: State<'_, AppState>,
    id: SessionId,
    text: String,
    images: Vec<u32>,
    mentions: Vec<ProviderId>,
) -> CommandResult<i64> {
    let prompt = prompt(&state, text, &images)?;
    let sent = state.sessions.send_mentioning(&id, prompt, &mentions);
    // Saving the files runs git.
    let message = state.cancellable(sent).await?;
    // Kept until now so a failed message can be retried.
    lock(&state.images).retain(|(image_id, _)| !images.contains(image_id));
    Ok(message)
}

/// The tasks that started in a page of history: after message `from` and before `before`, or until
/// now.
#[tauri::command]
pub(super) async fn session_tasks(
    state: State<'_, AppState>,
    id: SessionId,
    from: i64,
    before: Option<i64>,
) -> CommandResult<Vec<TaskSummary>> {
    Ok(state.storage.task_summaries(id, from, before).await?)
}

/// What the agent of a task wrote, also while it works.
#[tauri::command]
pub(super) async fn task_text(
    state: State<'_, AppState>,
    id: SessionId,
    task: i64,
) -> CommandResult<Option<String>> {
    Ok(state.sessions.task_text(&id, task).await?)
}

/// Stops the agent of a task, if it is still working.
#[tauri::command]
pub(super) async fn stop_task(
    state: State<'_, AppState>,
    id: SessionId,
    task: i64,
) -> CommandResult<()> {
    state.sessions.stop_task(&id, task).await;
    Ok(())
}

/// What was chosen for the agents that do tasks in this session only.
#[tauri::command]
pub(super) async fn guest_models(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<BTreeMap<ProviderId, AgentModel>> {
    Ok(state.storage.guest_models(id).await?)
}

/// Chooses what an agent uses for the tasks of this session only.
#[tauri::command]
pub(super) async fn set_guest_model(
    state: State<'_, AppState>,
    id: SessionId,
    agent: ProviderId,
    chosen: AgentModel,
) -> CommandResult<()> {
    Ok(state.storage.set_guest_model(id, agent, chosen).await?)
}

/// Asks another agent to review the uncommitted changes, only reading. Resolves with what it found,
/// or `None` if it was stopped.
#[tauri::command]
pub(super) async fn review_changes(
    state: State<'_, AppState>,
    id: SessionId,
    agent: ProviderId,
    chosen: AgentModel,
) -> CommandResult<Option<Review>> {
    Ok(state.sessions.review(&id, &agent, chosen).await?)
}

/// Stops the review of a session.
#[tauri::command]
pub(super) async fn stop_review(state: State<'_, AppState>, id: SessionId) -> CommandResult<()> {
    state.sessions.stop_review(&id).await;
    Ok(())
}

/// Where the session can go back to. `None` if its folder is not under git.
#[tauri::command]
pub(super) async fn restore_points(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Option<Vec<RestorePoint>>> {
    state.cancellable(state.sessions.restore_points(&id)).await
}

/// The UI asks the user to confirm before calling this.
#[tauri::command]
pub(super) async fn restore_session(
    state: State<'_, AppState>,
    id: SessionId,
    point: i64,
) -> CommandResult<()> {
    state.cancellable(state.sessions.restore(&id, point)).await
}

/// Stops the agent and returns the messages it had not read, which leave the history.
#[tauri::command]
pub(super) async fn stop_session(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Vec<i64>> {
    Ok(state.sessions.stop(&id).await?)
}

/// Messages waiting for the agent to read them.
#[tauri::command]
pub(super) async fn queued_messages(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Vec<i64>> {
    Ok(state.sessions.queued(&id))
}

#[tauri::command]
pub(super) async fn pending_permissions(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Vec<PermissionRequest>> {
    Ok(state.sessions.pending_permissions(&id))
}

#[tauri::command]
pub(super) async fn respond_permission(
    state: State<'_, AppState>,
    id: SessionId,
    request: PermissionId,
    decision: PermissionDecision,
) -> CommandResult<()> {
    Ok(state.sessions.respond(&id, &request, decision).await?)
}

#[tauri::command]
pub(super) async fn pending_questions(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Vec<QuestionRequest>> {
    Ok(state.sessions.pending_questions(&id))
}

/// Returns the message the answers were stored as, or `None` if the user declined.
#[tauri::command]
pub(super) async fn answer_questions(
    state: State<'_, AppState>,
    id: SessionId,
    request: QuestionId,
    reply: QuestionReply,
) -> CommandResult<Option<Answered>> {
    // It may send a message, and saving the files before it runs git.
    let answered = state.sessions.answer(&id, &request, reply);
    state.cancellable(answered).await
}

#[tauri::command]
pub(super) async fn stop_subagent(
    state: State<'_, AppState>,
    id: SessionId,
    subagent: SubagentId,
) -> CommandResult<()> {
    Ok(state.sessions.stop_subagent(&id, &subagent).await?)
}

#[tauri::command]
pub(super) async fn running_subagents(
    state: State<'_, AppState>,
    id: SessionId,
) -> CommandResult<Vec<RunningSubagent>> {
    Ok(state.sessions.subagents(&id))
}

#[tauri::command]
pub(super) async fn suggested_workspace(
    state: State<'_, AppState>,
    project: ProjectId,
) -> CommandResult<Workspace> {
    Ok(state.sessions.suggested_workspace(&project))
}
