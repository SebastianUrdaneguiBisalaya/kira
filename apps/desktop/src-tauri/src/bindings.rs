//! Writes the TypeScript version of every type that crosses IPC, and fails if
//! the committed file is out of date. `make bindings` updates it.

use std::{fmt::Write, fs, path::Path};

use kira_core::Page;
use ts_rs::{Config, TS};

fn generate() -> String {
    let config = Config::new().with_large_int("number");
    let mut file = String::from("// Generated from Rust by `make bindings`. Do not edit.\n");
    macro_rules! export {
        ($($type:ty),+ $(,)?) => {
            $(let _ = write!(file, "\nexport {}\n", <$type>::decl(&config));)+
        };
    }
    export!(
        crate::error::ErrorCode,
        crate::error::CommandError,
        crate::state::Feed,
        crate::commands::ProviderInfo,
        crate::commands::NewSessionRequest,
        crate::commands::IssueSessionRequest,
        crate::commands::IssueSession,
        crate::commands::PullRequestSessionRequest,
        crate::commands::GitHubTarget,
        crate::commands::MenuLabels,
        crate::commands::AvailableUpdate,
        crate::commands::DownloadProgress,
        kira_core::SessionId,
        kira_core::ProviderId,
        kira_core::ModelId,
        kira_core::ResumeToken,
        kira_core::SubagentId,
        kira_core::ToolCallId,
        kira_core::PermissionId,
        kira_core::QuestionId,
        Page<(), ()>,
        kira_core::Role,
        kira_core::Message,
        kira_core::Subagent,
        kira_core::AgentEvent,
        kira_core::PermissionRequest,
        kira_core::PermissionDecision,
        kira_core::QuestionRequest,
        kira_core::Question,
        kira_core::QuestionOption,
        kira_core::QuestionReply,
        kira_sessions::Answered,
        kira_core::PermissionMode,
        kira_core::Effort,
        kira_core::SessionState,
        kira_core::Model,
        kira_core::Capabilities,
        kira_core::SlashCommand,
        kira_core::Usage,
        kira_core::UsageLimit,
        kira_storage::ContextUse,
        kira_storage::ProviderLimits,
        kira_core::ToolKind,
        kira_core::ExtensionUse,
        kira_storage::ProjectId,
        kira_storage::Project,
        kira_storage::SessionRecord,
        kira_storage::SessionCursor,
        kira_storage::SessionFilter,
        kira_storage::ProjectSessions,
        kira_storage::StoredMessage,
        kira_storage::MessageMatch,
        kira_storage::Fragment,
        kira_storage::RestorePoint,
        kira_storage::TurnExtensions,
        kira_storage::Theme,
        kira_storage::Locale,
        kira_storage::InterfaceFont,
        kira_storage::CodeFont,
        kira_storage::HeadingFont,
        kira_storage::FontSize,
        kira_storage::HeatmapPalette,
        kira_storage::Tint,
        kira_storage::AgentModel,
        kira_storage::Settings,
        kira_system::Editor,
        kira_system::AgentCli,
        kira_git::News,
        kira_git::GhState,
        kira_git::Tools,
        kira_git::FinishedChecks,
        kira_sessions::SessionUpdate,
        kira_sessions::Change,
        kira_sessions::RunningSubagent,
        kira_sessions::GuestUpdate,
        kira_sessions::RunningGuest,
        kira_sessions::Finding,
        kira_sessions::Review,
        kira_sessions::Overlap,
        kira_sessions::Workspace,
        kira_sessions::LeftoverWorktree,
        kira_sessions::LeftoverState,
        kira_git::Status,
        kira_git::FileChange,
        kira_git::ChangeKind,
        kira_git::Diff,
        kira_git::Selection,
        kira_git::Branch,
        kira_git::Worktree,
        kira_git::Removal,
        kira_git::UploadPreview,
        kira_git::Visibility,
        kira_git::NewRepository,
        kira_git::RemoteRepository,
        kira_git::Profile,
        kira_git::Contributions,
        kira_git::ContributionDay,
        kira_git::Filter,
        kira_git::ItemState,
        kira_git::ItemKind,
        kira_git::Label,
        kira_git::Issue,
        kira_git::IssueDetail,
        kira_git::Comment,
        kira_git::PullRequest,
        kira_git::PullRequestDetail,
        kira_git::Check,
        kira_git::CheckResult,
        kira_git::MergeMethod,
        kira_git::NewPullRequest,
        kira_git::RunState,
        kira_git::WorkflowRun,
        kira_git::RunDetail,
        kira_git::Job,
        kira_git::Step,
        kira_git::Log,
        kira_git::Feedback,
        kira_git::FailedCheck,
        kira_git::FeedbackComment,
        kira_git::ReviewThread,
        kira_git::Rerun,
        kira_terminal::Size,
        kira_voice::ModelStatus,
        kira_voice::ModelProgress,
        kira_core::DictationLanguage,
        kira_core::DictationModel,
        kira_voice::DictationEvent,
    );
    file
}

#[test]
fn typescript_types_are_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/ipc/src/bindings.ts");
    let generated = generate();
    if std::env::var_os("KIRA_UPDATE_BINDINGS").is_some() {
        fs::write(&path, &generated).expect("writes the bindings");
    }
    let committed = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed.replace("\r\n", "\n") == generated,
        "run `make bindings` and commit packages/ipc/src/bindings.ts"
    );
}
