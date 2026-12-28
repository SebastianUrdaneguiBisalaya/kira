//! What the UI can ask for. Each command validates, calls a crate and maps the
//! error.

mod desktop;
mod git;
mod github;
mod projects;
mod sessions;
mod statistics;
mod storage;
mod terminal;
mod updates;
mod voice;

use tauri::{AppHandle, ipc::Invoke};

#[cfg(any(test, target_os = "macos"))]
#[cfg(test)]
pub(crate) use desktop::AgentCli;
pub(crate) use desktop::MenuLabels;
// Named by the type export.
#[cfg(test)]
pub(crate) use github::GitHubTarget;
#[cfg(test)]
pub(crate) use sessions::{
    IssueSession, IssueSessionRequest, NewSessionRequest, ProviderInfo, PullRequestSessionRequest,
};
#[cfg(test)]
pub(crate) use updates::{AvailableUpdate, DownloadProgress};

/// Quits after the user confirmed it.
#[tauri::command]
fn confirm_quit(app: AppHandle) {
    app.exit(0);
}

pub(crate) fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        confirm_quit,
        desktop::get_settings,
        desktop::save_settings,
        desktop::list_editors,
        desktop::agent_clis,
        desktop::developer_tools,
        desktop::open_in_editor,
        desktop::open_link,
        desktop::open_notification_settings,
        desktop::watch_github,
        desktop::unwatch_github,
        desktop::set_menu_labels,
        updates::check_for_update,
        updates::install_update,
        voice::voice_models,
        voice::download_voice_model,
        voice::cancel_voice_download,
        voice::delete_voice_model,
        voice::start_dictation,
        voice::stop_dictation,
        projects::list_projects,
        projects::list_available_projects,
        projects::add_project,
        projects::create_project,
        projects::remove_project,
        projects::leftover_worktrees,
        projects::remove_leftover_worktree,
        sessions::providers,
        sessions::slash_commands,
        sessions::search_files,
        sessions::watch_sessions,
        sessions::refresh_branch,
        sessions::refresh_branches,
        sessions::list_sessions,
        sessions::session_counts,
        sessions::working_tasks,
        sessions::get_session,
        sessions::create_session,
        sessions::start_issue_session,
        sessions::pull_request_session,
        sessions::session_overlaps,
        sessions::rename_session,
        sessions::generate_session_title,
        sessions::set_session_settings,
        sessions::delete_session,
        sessions::session_messages,
        sessions::search_messages,
        sessions::session_extensions,
        sessions::session_extensions,
        sessions::session_usage,
        sessions::usage_limits,
        sessions::refresh_usage_limits,
        sessions::session_context,
        sessions::attach_image,
        sessions::send_message,
        sessions::session_tasks,
        sessions::task_text,
        sessions::stop_task,
        sessions::guest_models,
        sessions::set_guest_model,
        sessions::review_changes,
        sessions::stop_review,
        sessions::restore_points,
        sessions::restore_session,
        sessions::stop_session,
        sessions::queued_messages,
        sessions::pending_permissions,
        sessions::respond_permission,
        sessions::pending_questions,
        sessions::answer_questions,
        sessions::running_subagents,
        sessions::stop_subagent,
        sessions::suggested_workspace,
        statistics::statistics,
        statistics::activity,
        storage::database_size,
        storage::delete_statistics,
        storage::delete_all_data,
        git::git_init,
        git::git_status,
        git::git_diff,
        git::git_commit,
        git::git_branches,
        git::git_create_branch,
        git::git_worktrees,
        git::git_remove_worktree,
        git::git_upload_preview,
        git::git_publish,
        github::github_check,
        github::github_full_name,
        github::github_repositories,
        github::github_profile,
        github::github_avatar,
        github::github_organization_picture,
        github::github_contributions,
        github::github_clone,
        github::github_create_repository,
        github::github_delete_repository,
        github::github_issues,
        github::github_issue,
        github::github_create_issue,
        github::github_edit_issue,
        github::github_pull_requests,
        github::github_pull_request,
        github::github_pull_request_of_branch,
        github::github_feedback,
        github::github_create_pull_request,
        github::github_merge,
        github::github_comment,
        github::github_close,
        github::github_reopen,
        github::github_runs,
        github::github_run,
        github::github_failed_log,
        github::github_rerun,
        github::github_cancel_run,
        terminal::terminal_open,
        terminal::terminal_write,
        terminal::terminal_resize,
        terminal::terminal_close,
    ]
}
