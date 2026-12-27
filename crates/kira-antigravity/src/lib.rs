//! Driver for Antigravity: runs the user's installed Antigravity CLI as an Agent Client Protocol
//! server.
//!
//! The CLI runs unmodified and handles its own sign-in. This crate never reads,
//! stores or forwards credentials.

#![warn(missing_docs)]

mod dialect;
mod limits;

use std::{
    env,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use kira_acp::{Dialect, Launch, Settings};
use kira_core::{
    AgentDriver, AgentSession, Capabilities, DriverFuture, Effort, Error, Model, ModelId,
    PermissionMode, ProviderId, Result, ResumeToken, SessionConfig, SlashCommand, UsageLimit,
    find_program,
};
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::dialect::Antigravity;

const PROGRAM: &str = "agy";
const PROVIDER: &str = "antigravity";
/// How long the list of models is kept. Asking starts a process.
const MODELS_KEPT: Duration = Duration::from_secs(10 * 60);

/// Kira's levels of effort and the names the CLI gives them.
const EFFORTS: [(Effort, &str); 4] = [
    (Effort::Low, "low"),
    (Effort::Medium, "medium"),
    (Effort::High, "high"),
    (Effort::XHigh, "xhigh"),
];

/// The Antigravity provider.
#[derive(Debug, Default)]
pub struct AntigravityDriver {
    program: Option<PathBuf>,
    models: Mutex<Option<(Instant, Vec<Model>)>>,
}

impl AntigravityDriver {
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
            // The second one is where it installs itself on Windows.
            .or_else(|| find_program(PROGRAM, &["AppData/Local/agy/bin"]))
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
        kira_acp::open(launch(&program), dialect(), &config, resume.as_ref()).await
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
    Arc::new(Antigravity)
}

impl AgentDriver for AntigravityDriver {
    fn id(&self) -> ProviderId {
        ProviderId::new(PROVIDER)
    }

    fn name(&self) -> String {
        "Antigravity CLI".to_owned()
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
            let program = self.program()?;
            let settings =
                kira_acp::settings(launch(&program), dialect(), &env::temp_dir()).await?;
            let models = models(&settings);
            *kept = Some((Instant::now(), models.clone()));
            Ok(models)
        })
    }

    fn commands<'a>(&'a self, working_dir: &'a Path) -> DriverFuture<'a, Vec<SlashCommand>> {
        Box::pin(async move {
            let program = self.program()?;
            let mut commands = kira_acp::commands(launch(&program), dialect(), working_dir).await?;
            // The mode of a session is chosen in Kira.
            commands.retain(|command| command.name != "plan");
            Ok(commands)
        })
    }

    fn limits(&self) -> DriverFuture<'_, Vec<UsageLimit>> {
        Box::pin(async { limits::read(&self.program()?, &env::temp_dir()).await })
    }

    fn start(&self, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, None))
    }

    fn resume(&self, token: ResumeToken, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, Some(token)))
    }
}

/// The CLI also lists each model once per effort it accepts, as `model-effort`.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Opened {
    models: Variants,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Variants {
    available_models: Vec<Variant>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Variant {
    model_id: String,
}

/// The models the CLI offers. The efforts it says are those of the current model, so the ones of
/// each come from its variants.
fn models(settings: &Settings) -> Vec<Model> {
    let variants = Opened::deserialize(&settings.raw)
        .unwrap_or_default()
        .models
        .available_models;
    let accepts = |model: &str, effort: &str| {
        variants.iter().any(|variant| {
            let rest = variant.model_id.strip_prefix(model);
            rest.and_then(|rest| rest.strip_prefix('-')) == Some(effort)
        })
    };
    let models = settings.models.iter().map(|model| Model {
        id: ModelId::new(&model.id),
        name: model.name.clone(),
        efforts: EFFORTS
            .iter()
            .filter(|(_, name)| accepts(&model.id, name))
            .map(|(effort, _)| *effort)
            .collect(),
    });
    models.collect()
}
