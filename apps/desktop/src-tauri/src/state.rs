//! Everything that lives as long as the app.

use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use kira_antigravity::AntigravityDriver;
use kira_claude::ClaudeDriver;
use kira_codex::CodexDriver;
use kira_core::{AgentDriver, Image, ProviderId};
use kira_opencode::OpenCodeDriver;
use kira_sessions::SessionManager;
use kira_storage::{Project, ProjectId, Storage};
use kira_terminal::Terminal;
use kira_voice::{Dictation, ModelStore};
use serde::Serialize;
use tauri::{async_runtime::JoinHandle, ipc::Channel};
use tauri_plugin_updater::Update;
use tokio::sync::{oneshot, watch};
use ts_rs::TS;

use crate::error::{CommandError, CommandResult, ErrorCode};

/// Folder of the worktrees Kira creates.
const WORKTREES: &str = "worktrees";
/// Longest quitting waits for agents to stop.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(10);
/// Time for cancelled `git` and `gh` commands to kill their processes.
const CANCEL_GRACE: Duration = Duration::from_millis(100);

/// What the UI receives while it watches the sessions.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Feed {
    Update {
        update: kira_sessions::SessionUpdate,
    },
    /// Updates were dropped because the UI fell behind: reload what is shown.
    Missed,
    /// The user wants to quit while sessions are active. Answer with
    /// `confirm_quit`, or ignore it to stay.
    QuitRequested { active_sessions: u32 },
}

/// The UI's subscription. There is one: a new one replaces it.
pub(crate) struct Watcher {
    pub(crate) channel: Channel<Feed>,
    pub(crate) task: JoinHandle<()>,
}

pub(crate) type Terminals = Arc<Mutex<HashMap<u32, Arc<Terminal>>>>;

pub(crate) struct AppState {
    pub(crate) storage: Storage,
    pub(crate) sessions: SessionManager,
    pub(crate) drivers: Vec<Arc<dyn AgentDriver>>,
    pub(crate) data_dir: PathBuf,
    pub(crate) terminals: Terminals,
    /// Images waiting to be sent, oldest first.
    pub(crate) images: Mutex<VecDeque<(u32, Image)>>,
    pub(crate) watcher: Mutex<Option<Watcher>>,
    /// The periodic check of the open project.
    pub(crate) github_watch: Mutex<Option<JoinHandle<()>>>,
    /// The newer version found by the last check.
    pub(crate) update: Mutex<Option<Update>>,
    pub(crate) voice_models: ModelStore,
    /// The current dictation. Dropping it releases the microphone and model.
    pub(crate) dictation: Mutex<Option<Dictation>>,
    /// Dropping it cancels the model download.
    pub(crate) voice_download: Mutex<Option<oneshot::Sender<()>>>,
    next_id: Mutex<u32>,
    quitting: watch::Sender<bool>,
}

/// The data stays consistent even if a holder panicked.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    pub(crate) async fn open(data_dir: PathBuf) -> CommandResult<Self> {
        std::fs::create_dir_all(&data_dir).map_err(CommandError::other)?;
        let storage = Storage::open(data_dir.join("kira.db")).await?;
        let drivers: Vec<Arc<dyn AgentDriver>> = vec![
            Arc::new(ClaudeDriver::new()),
            Arc::new(CodexDriver::new()),
            Arc::new(AntigravityDriver::new()),
            Arc::new(OpenCodeDriver::new()),
        ];
        Ok(Self {
            sessions: SessionManager::new(
                storage.clone(),
                drivers.clone(),
                data_dir.join(WORKTREES),
            ),
            storage,
            drivers,
            voice_models: ModelStore::new(data_dir.join("models")),
            dictation: Mutex::default(),
            voice_download: Mutex::default(),
            data_dir,
            terminals: Terminals::default(),
            images: Mutex::default(),
            watcher: Mutex::default(),
            github_watch: Mutex::default(),
            update: Mutex::default(),
            next_id: Mutex::default(),
            quitting: watch::Sender::new(false),
        })
    }

    /// Where Kira keeps the worktrees it creates, in one folder per project.
    pub(crate) fn worktrees_dir(&self) -> PathBuf {
        self.data_dir.join(WORKTREES)
    }

    /// An id for a terminal or an image.
    pub(crate) fn next_id(&self) -> u32 {
        let mut id = lock(&self.next_id);
        *id = id.wrapping_add(1);
        *id
    }

    pub(crate) fn driver(&self, id: &ProviderId) -> CommandResult<&Arc<dyn AgentDriver>> {
        self.drivers
            .iter()
            .find(|driver| &driver.id() == id)
            .ok_or_else(|| CommandError::not_found("provider"))
    }

    pub(crate) async fn project(&self, id: &ProjectId) -> CommandResult<Project> {
        self.storage
            .projects()
            .await?
            .into_iter()
            .find(|project| &project.id == id)
            .ok_or_else(|| CommandError::not_found("project"))
    }

    /// Runs a command that starts processes, abandoning it if the app quits.
    /// Dropping it kills them.
    pub(crate) async fn cancellable<T, E: Into<CommandError>>(
        &self,
        work: impl Future<Output = Result<T, E>>,
    ) -> CommandResult<T> {
        let mut quitting = self.quitting.subscribe();
        tokio::select! {
            result = work => result.map_err(Into::into),
            _ = quitting.wait_for(|quitting| *quitting) => {
                Err(CommandError::new(ErrorCode::Cancelled, "Kira is quitting"))
            }
        }
    }

    /// Ends every child process: agents, terminals, `git` and `gh`.
    pub(crate) async fn shutdown(&self) {
        self.quitting.send_replace(true);
        drop(lock(&self.dictation).take());
        match tokio::time::timeout(SHUTDOWN_LIMIT, self.sessions.shutdown()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => eprintln!("could not stop every agent: {error}"),
            Err(_) => eprintln!("agents did not stop in time"),
        }
        // Dropping a terminal kills its process tree.
        let terminals: Vec<_> = lock(&self.terminals).drain().collect();
        drop(terminals);
        tokio::time::sleep(CANCEL_GRACE).await;
    }
}
