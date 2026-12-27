//! Driver for Claude: runs the user's installed Claude Code CLI in streaming
//! JSON mode.
//!
//! The CLI runs unmodified and handles its own sign-in. This crate never reads,
//! stores or forwards credentials.

#![warn(missing_docs)]

mod commands;
mod limits;
mod parser;
mod process;
mod title;
mod tools;

use std::{
    env, io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use kira_core::{
    AgentDriver, AgentSession, Capabilities, DriverFuture, Effort, Error, Model, ModelId,
    PermissionMode, ProviderId, Result, ResumeToken, SessionConfig, SlashCommand, UsageLimit,
    find_program, hide_console,
};
use tokio::{process::Command, sync::Mutex, time::timeout};

use crate::parser::Parser;

const PROGRAM: &str = "claude";
const PROVIDER: &str = "claude";
const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
/// How long the names of the models are kept. Asking starts a process.
const MODELS_KEPT: Duration = Duration::from_secs(10 * 60);

/// Model aliases of the CLI and the names shown when it does not give its own.
/// Aliases always resolve to the latest version, so this list does not go
/// stale with each release; the CLI says which version that is.
const MODELS: [(&str, &str); 4] = [
    ("opus", "Opus"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
    ("fable", "Fable"),
];

/// Every model accepts all of them.
const EFFORTS: [Effort; 5] = [
    Effort::Low,
    Effort::Medium,
    Effort::High,
    Effort::XHigh,
    Effort::Max,
];

/// The Claude provider.
#[derive(Debug, Default)]
pub struct ClaudeDriver {
    program: Option<PathBuf>,
    /// Remembers a successful check, to avoid spawning a process per session.
    signed_in: AtomicBool,
    /// The last models named by the CLI, and when.
    models: Mutex<Option<(Instant, Vec<Model>)>>,
}

impl ClaudeDriver {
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

    /// Version reported by the installed CLI.
    ///
    /// # Errors
    ///
    /// Fails if the CLI is not installed or does not answer in time.
    pub async fn version(&self) -> Result<String> {
        let program = self.program()?;
        let mut command = Command::new(&program);
        command
            .arg("--version")
            .stdin(Stdio::null())
            .kill_on_drop(true);
        hide_console(command.as_std_mut());
        let output = timeout(CHECK_TIMEOUT, command.output())
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(spawn_error)?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    fn program(&self) -> Result<PathBuf> {
        self.program
            .clone()
            .or_else(|| find_program(PROGRAM, &[".claude/local"]))
            .ok_or_else(not_installed)
    }

    /// Asks the CLI whether it has an account. Only the exit code is used: the
    /// output describes the account and is none of Kira's business.
    async fn check_sign_in(&self, program: &Path) -> Result<()> {
        if self.signed_in.load(Ordering::Relaxed) {
            return Ok(());
        }
        let mut command = Command::new(program);
        command
            .args(["auth", "status"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        hide_console(command.as_std_mut());
        let status = timeout(CHECK_TIMEOUT, command.status())
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(spawn_error)?;
        if !status.success() {
            return Err(Error::NotAuthenticated {
                provider: self.id(),
            });
        }
        self.signed_in.store(true, Ordering::Relaxed);
        Ok(())
    }

    async fn open(
        &self,
        config: SessionConfig,
        resume: Option<ResumeToken>,
    ) -> Result<AgentSession> {
        if !MODELS.iter().any(|(id, _)| *id == config.model.as_str()) {
            return Err(Error::UnknownModel(config.model));
        }
        // Checked here because a missing directory and a missing program
        // produce the same OS error when spawning.
        if !config.working_dir.is_dir() {
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} is not a directory", config.working_dir.display()),
            )));
        }
        let program = self.program()?;
        self.check_sign_in(&program).await?;
        process::spawn(
            &program,
            &arguments(&config, resume.as_ref()),
            &config.working_dir,
            Parser::new(config.spent_usd),
            config.tools.as_ref(),
        )
        .await
    }
}

impl AgentDriver for ClaudeDriver {
    fn id(&self) -> ProviderId {
        ProviderId::new(PROVIDER)
    }

    fn name(&self) -> String {
        "Claude Code".to_owned()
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
            cost: true,
            permission_modes: vec![
                PermissionMode::Ask,
                PermissionMode::AcceptEdits,
                PermissionMode::Plan,
            ],
            efforts: EFFORTS.to_vec(),
        }
    }

    fn models(&self) -> DriverFuture<'_, Vec<Model>> {
        Box::pin(async {
            let program = self.program()?;
            // Held while asking, so that asking twice at once starts one process.
            let mut kept = self.models.lock().await;
            if let Some((at, models)) = kept.as_ref()
                && at.elapsed() < MODELS_KEPT
            {
                return Ok(models.clone());
            }
            let asked = timeout(
                CHECK_TIMEOUT,
                commands::model_names(&program, &env::temp_dir()),
            )
            .await;
            // The aliases work without their version, so a CLI that does not
            // say it is no reason to offer no models.
            let Ok(Ok(names)) = asked else {
                return Ok(models(&[]));
            };
            let models = models(&names);
            *kept = Some((Instant::now(), models.clone()));
            Ok(models)
        })
    }

    fn commands<'a>(&'a self, working_dir: &'a Path) -> DriverFuture<'a, Vec<SlashCommand>> {
        Box::pin(async move { commands::list(&self.program()?, working_dir).await })
    }

    fn limits(&self) -> DriverFuture<'_, Vec<UsageLimit>> {
        Box::pin(async { limits::read(&self.program()?, &env::temp_dir()).await })
    }

    fn title<'a>(&'a self, message: &'a str) -> DriverFuture<'a, Option<String>> {
        Box::pin(async move { title::write(&self.program()?, &env::temp_dir(), message).await })
    }

    fn start(&self, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, None))
    }

    fn resume(&self, token: ResumeToken, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(self.open(config, Some(token)))
    }
}

/// The models offered, with the names the CLI gives to their aliases.
fn models(names: &[(String, String)]) -> Vec<Model> {
    MODELS
        .iter()
        .map(|(id, fallback)| Model {
            id: ModelId::new(*id),
            name: names
                .iter()
                .find(|(alias, _)| alias == id)
                .map_or_else(|| (*fallback).to_owned(), |(_, name)| name.clone()),
            efforts: EFFORTS.to_vec(),
        })
        .collect()
}

/// Command line of a session. Values use `--flag=value` so that one starting
/// with a dash cannot be read as another flag.
fn arguments(config: &SessionConfig, resume: Option<&ResumeToken>) -> Vec<String> {
    let permission_mode = match config.permission_mode {
        PermissionMode::Ask => "manual",
        PermissionMode::AcceptEdits => "acceptEdits",
        PermissionMode::Plan => "plan",
    };
    let mut arguments: Vec<String> = [
        "--print",
        "--input-format=stream-json",
        "--output-format=stream-json",
        "--verbose",
        "--include-partial-messages",
        // Sends each message back when the agent reads it, even in the middle of a turn.
        "--replay-user-messages",
        // Approval requests arrive on stdout and are answered on stdin.
        "--permission-prompt-tool=stdio",
    ]
    .map(str::to_owned)
    .into();
    arguments.push(format!("--model={}", config.model));
    arguments.push(format!("--permission-mode={permission_mode}"));
    if let Some(effort) = config.effort {
        let effort = match effort {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::XHigh => "xhigh",
            Effort::Max => "max",
        };
        arguments.push(format!("--effort={effort}"));
    }
    if let Some(token) = resume {
        arguments.push(format!("--resume={token}"));
    }
    arguments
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

#[cfg(test)]
mod tests {
    use super::*;

    fn config(permission_mode: PermissionMode) -> SessionConfig {
        SessionConfig {
            working_dir: ".".into(),
            model: ModelId::new("haiku"),
            permission_mode,
            effort: None,
            spent_usd: 0.0,
            tools: None,
        }
    }

    #[test]
    fn builds_arguments_without_bypassing_permissions() {
        let args = arguments(&config(PermissionMode::Ask), None);
        assert!(args.contains(&"--permission-mode=manual".to_owned()));
        assert!(args.contains(&"--model=haiku".to_owned()));
        assert!(args.contains(&"--permission-prompt-tool=stdio".to_owned()));
        assert!(args.contains(&"--replay-user-messages".to_owned()));
        assert!(!args.iter().any(|arg| arg.contains("skip-permissions")));
        assert!(!args.iter().any(|arg| arg.starts_with("--resume")));
    }

    #[test]
    fn passes_the_effort_only_when_one_is_chosen() {
        let mut chosen = config(PermissionMode::Ask);
        assert!(
            !arguments(&chosen, None)
                .iter()
                .any(|arg| arg.starts_with("--effort"))
        );
        chosen.effort = Some(Effort::XHigh);
        assert!(arguments(&chosen, None).contains(&"--effort=xhigh".to_owned()));
    }

    #[test]
    fn keeps_a_hostile_resume_token_inside_its_flag() {
        let token = ResumeToken::new("--dangerously-skip-permissions");
        let args = arguments(&config(PermissionMode::Plan), Some(&token));
        assert_eq!(
            args.last().map(String::as_str),
            Some("--resume=--dangerously-skip-permissions")
        );
    }

    #[tokio::test]
    async fn reports_a_missing_cli() {
        let driver = ClaudeDriver::with_program("/nonexistent/claude");
        assert!(matches!(
            driver.start(config(PermissionMode::Ask)).await,
            Err(Error::NotInstalled { .. })
        ));
    }
}
