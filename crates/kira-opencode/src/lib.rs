//! Driver for OpenCode: runs the user's installed `opencode` as an Agent Client Protocol server.
//!
//! The CLI runs unmodified and handles its own sign-in. This crate never reads,
//! stores or forwards credentials.

#![warn(missing_docs)]

mod dialect;
mod permissions;

use std::{
    env,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use kira_acp::{Choice, Dialect, Launch};
use kira_core::{
    AgentDriver, AgentSession, Capabilities, DriverFuture, Effort, Error, Model, ModelId,
    PermissionMode, ProviderId, Result, ResumeToken, SessionConfig, SlashCommand, find_program,
};
use tokio::sync::Mutex;

use crate::dialect::OpenCode;

const PROGRAM: &str = "opencode";
const PROVIDER: &str = "opencode";
/// How long the list of models is kept. Asking starts a process.
const MODELS_KEPT: Duration = Duration::from_secs(10 * 60);

/// Kira's levels of effort and the names the CLI gives them. Some models have others, which Kira
/// does not offer.
const EFFORTS: [(Effort, &str); 5] = [
    (Effort::Low, "low"),
    (Effort::Medium, "medium"),
    (Effort::High, "high"),
    (Effort::XHigh, "xhigh"),
    (Effort::Max, "max"),
];

/// The OpenCode provider.
#[derive(Debug, Default)]
pub struct OpenCodeDriver {
    program: Option<PathBuf>,
    models: Mutex<Option<(Instant, Vec<Model>)>>,
}

impl OpenCodeDriver {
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
            // Where its install script puts it.
            .or_else(|| find_program(PROGRAM, &[".opencode/bin"]))
            .ok_or_else(|| Error::NotInstalled {
                program: PROGRAM.to_owned(),
            })
    }

    async fn open(
        &self,
        config: SessionConfig,
        resume: Option<ResumeToken>,
    ) -> Result<AgentSession> {
        let program = self.program()?;
        let agents = permissions::agents(&program, &config.working_dir).await?;
        let rules = permissions::config(&agents, config.permission_mode);
        let launch = Launch {
            env: &[(permissions::CONFIG, &rules)],
            ..launch(&program)
        };
        kira_acp::open(launch, dialect(), &config, resume.as_ref()).await
    }
}

fn launch(program: &Path) -> Launch<'_> {
    Launch {
        program,
        args: &["acp"],
        env: &[],
    }
}

fn dialect() -> Arc<dyn Dialect> {
    Arc::new(OpenCode)
}

impl AgentDriver for OpenCodeDriver {
    fn id(&self) -> ProviderId {
        ProviderId::new(PROVIDER)
    }

    fn name(&self) -> String {
        "OpenCode".to_owned()
    }

    fn is_installed(&self) -> bool {
        self.program().is_ok()
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resume: true,
            subagents: true,
            // The protocol has no way to stop only one.
            stop_subagents: false,
            images: true,
            commands: true,
            tools: true,
            cost: true,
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
            let program = self.program()?;
            let found = kira_acp::efforts(launch(&program), dialect(), &env::temp_dir()).await?;
            let models: Vec<_> = found.into_iter().map(model).collect();
            *kept = Some((Instant::now(), models.clone()));
            Ok(models)
        })
    }

    fn commands<'a>(&'a self, working_dir: &'a Path) -> DriverFuture<'a, Vec<SlashCommand>> {
        Box::pin(async move {
            let program = self.program()?;
            kira_acp::commands(launch(&program), dialect(), working_dir).await
        })
    }

    fn start(&self, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, None))
    }

    fn resume(&self, token: ResumeToken, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, Some(token)))
    }
}

fn model((model, efforts): (Choice, Vec<Choice>)) -> Model {
    let accepts = |name: &str| efforts.iter().any(|effort| effort.id == name);
    Model {
        id: ModelId::new(model.id),
        name: model.name,
        efforts: EFFORTS
            .iter()
            .filter(|(_, name)| accepts(name))
            .map(|(effort, _)| *effort)
            .collect(),
    }
}
