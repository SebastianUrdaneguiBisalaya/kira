//! Driver for Codex: runs the user's installed Codex CLI as an `app-server`, its protocol for
//! graphical clients.
//!
//! The CLI runs unmodified and handles its own sign-in. This crate never reads,
//! stores or forwards credentials.

#![warn(missing_docs)]

mod approval;
mod catalog;
mod connection;
mod item;
mod parser;
mod session;
mod title;

use std::{
    env, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use kira_core::{
    AgentDriver, AgentSession, Capabilities, DriverFuture, Effort, Error, Model, PermissionMode,
    ProviderId, Result, ResumeToken, SessionConfig, SlashCommand, UsageLimit, find_program,
};
use tokio::sync::Mutex;

const PROGRAM: &str = "codex";
const PROVIDER: &str = "codex";
/// How long the list of models is kept. Asking starts a process.
const MODELS_KEPT: Duration = Duration::from_secs(10 * 60);

/// Kira's levels of effort and the names the CLI gives them.
const EFFORTS: [(Effort, &str); 5] = [
    (Effort::Low, "low"),
    (Effort::Medium, "medium"),
    (Effort::High, "high"),
    (Effort::XHigh, "xhigh"),
    (Effort::Max, "max"),
];

/// The Codex provider.
#[derive(Debug, Default)]
pub struct CodexDriver {
    program: Option<PathBuf>,
    models: Mutex<Option<(Instant, Vec<Model>)>>,
}

impl CodexDriver {
    /// A driver that looks for the installed CLI when it needs it.
    pub fn new() -> Self {
        Self::default()
    }

    /// A driver that runs the executable at `program`.
    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: Some(program.into()),
            ..Self::default()
        }
    }

    fn program(&self) -> Result<PathBuf> {
        self.program
            .clone()
            .or_else(|| find_program(PROGRAM, &[]))
            .ok_or_else(not_installed)
    }

    async fn open(
        &self,
        config: SessionConfig,
        resume: Option<ResumeToken>,
    ) -> Result<AgentSession> {
        check_folder(&config.working_dir)?;
        session::open(&self.program()?, &config, resume.as_ref()).await
    }
}

impl AgentDriver for CodexDriver {
    fn id(&self) -> ProviderId {
        ProviderId::new(PROVIDER)
    }

    fn name(&self) -> String {
        "Codex".to_owned()
    }

    fn is_installed(&self) -> bool {
        self.program().is_ok()
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resume: true,
            subagents: true,
            stop_subagents: true,
            images: true,
            commands: true,
            tools: true,
            // The CLI reports tokens but not what they cost.
            cost: false,
            permission_modes: vec![
                PermissionMode::Ask,
                PermissionMode::AcceptEdits,
                PermissionMode::Plan,
            ],
            efforts: EFFORTS.map(|(effort, _)| effort).to_vec(),
        }
    }

    fn models(&self) -> DriverFuture<'_, Vec<Model>> {
        Box::pin(async {
            // Held while asking, so that asking twice at once starts one process.
            let mut kept = self.models.lock().await;
            if let Some((at, models)) = kept.as_ref()
                && at.elapsed() < MODELS_KEPT
            {
                return Ok(models.clone());
            }
            let models = catalog::models(&self.program()?, &env::temp_dir()).await?;
            *kept = Some((Instant::now(), models.clone()));
            Ok(models)
        })
    }

    fn commands<'a>(&'a self, working_dir: &'a Path) -> DriverFuture<'a, Vec<SlashCommand>> {
        Box::pin(async move {
            check_folder(working_dir)?;
            catalog::commands(&self.program()?, working_dir).await
        })
    }

    fn limits(&self) -> DriverFuture<'_, Vec<UsageLimit>> {
        Box::pin(async { catalog::limits(&self.program()?, &env::temp_dir()).await })
    }

    fn title<'a>(&'a self, message: &'a str) -> DriverFuture<'a, Option<String>> {
        Box::pin(async move {
            let models = self.models().await?;
            title::write(&self.program()?, &env::temp_dir(), &models, message).await
        })
    }

    fn start(&self, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, None))
    }

    fn resume(&self, token: ResumeToken, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, Some(token)))
    }
}

/// Checked before starting the CLI because a missing directory and a missing program produce the
/// same OS error.
fn check_folder(dir: &Path) -> Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    Err(Error::Io(io::Error::new(
        io::ErrorKind::NotFound,
        format!("{} is not a directory", dir.display()),
    )))
}

fn not_installed() -> Error {
    Error::NotInstalled {
        program: PROGRAM.to_owned(),
    }
}

fn spawn_error(error: io::Error) -> Error {
    if error.kind() == io::ErrorKind::NotFound {
        not_installed()
    } else {
        Error::Io(error)
    }
}

/// Reads an answer of the CLI.
fn read<T: serde::de::DeserializeOwned>(answer: serde_json::Value) -> Result<T> {
    serde_json::from_value(answer).map_err(|error| Error::Protocol(error.to_string()))
}
