//! Conversations with the agent.

use std::{io, path::Path, sync::Arc, time::Duration};

use kira_core::{
    AgentSession, DriverFuture, Effort, Error, PermissionDecision, PermissionId, PermissionMode,
    Prompt, QuestionId, QuestionReply, Result, ResumeToken, SessionConfig, SessionHandle,
    SlashCommand, TOOL_SERVER,
};
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::{
    Choice, Dialect, Folder, Launch, Settings,
    approval::Pending,
    connection::{Client, Connection},
    translate::Translator,
};

/// How long the CLI has to say its commands once a session is open.
const COMMANDS_TIMEOUT: Duration = Duration::from_secs(10);

/// Checked before starting the CLI because a missing directory and a missing program produce the
/// same OS error.
fn folder(dir: &Path) -> Result<Folder> {
    if !dir.is_dir() {
        return Err(Error::Io(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not a directory", dir.display()),
        )));
    }
    Ok(Folder::new(dir.to_path_buf())?)
}

/// The protocol's name of an effort.
fn effort_id(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
        Effort::XHigh => "xhigh",
        Effort::Max => "max",
    }
}

/// Starts the CLI and opens a new conversation, or an earlier one.
///
/// # Errors
///
/// Fails if the CLI is not installed, nobody is signed in, or it does not accept the
/// configuration.
pub async fn open(
    launch: Launch<'_>,
    dialect: Arc<dyn Dialect>,
    config: &SessionConfig,
    resume: Option<&ResumeToken>,
) -> Result<AgentSession> {
    let mode = config.permission_mode;
    let mode_id = dialect.mode(mode);
    let holds = !dialect.takes_prompts_while_asking();
    let mut translator = Translator::new(dialect, mode, folder(&config.working_dir)?);
    translator.set_spent(config.spent_usd);
    if let Some(token) = resume {
        // The protocol does not make the CLI repeat it.
        translator.set_session(token.as_str());
    }
    let pending = translator.pending();
    let (connection, events) = Connection::open(launch, &config.working_dir, translator).await?;
    let client = &connection.client;

    let mut params = json!({ "cwd": config.working_dir, "mcpServers": servers(config) });
    let opened = match resume {
        Some(token) => {
            params["sessionId"] = token.as_str().into();
            // Unlike `session/load`, it does not repeat the history, which Kira has.
            client.request("session/resume", params).await?
        }
        None => client.request("session/new", params).await?,
    };
    let session = opened
        .get("sessionId")
        .and_then(Value::as_str)
        .or(resume.map(ResumeToken::as_str))
        .ok_or_else(|| Error::Protocol("the agent did not name the session".to_owned()))?
        .to_owned();

    let set = async |option: &str, value: &str| {
        let params = json!({ "sessionId": session, "configId": option, "value": value });
        client.request("session/set_config_option", params).await
    };
    let mut settings = Settings::read(opened);
    let model = config.model.as_str();
    let option = settings
        .model_option(model)
        .ok_or_else(|| Error::UnknownModel(config.model.clone()))?;
    // The answer brings the efforts of the new model.
    let changed = set(option, model).await?;
    settings = Settings::read(changed);
    if let Some(effort) = config.effort {
        let effort = effort_id(effort);
        let option = settings
            .effort_option(effort)
            .ok_or(Error::UnsupportedEffort)?;
        set(option, effort).await?;
    }
    // Better no session than one with more freedom than the user chose.
    let params = json!({ "sessionId": session, "modeId": mode_id });
    match client.request("session/set_mode", params).await {
        Err(Error::Protocol(_)) => return Err(Error::UnsupportedPermissionMode(mode)),
        other => other?,
    };

    Ok(AgentSession {
        handle: Box::new(Handle {
            connection,
            session,
            pending,
            holds,
        }),
        events,
    })
}

/// Kira's tools, added to the user's own servers for this conversation only.
fn servers(config: &SessionConfig) -> Vec<Value> {
    let tools = config.tools.iter();
    tools
        .map(|tools| {
            json!({
                "type": "http",
                "name": TOOL_SERVER,
                "url": tools.url,
                "headers": [{
                    "name": "Authorization",
                    "value": format!("Bearer {}", tools.token),
                }],
            })
        })
        .collect()
}

/// Opens a conversation in `dir` that no message is sent to, to ask what the CLI offers.
async fn ask<T>(
    launch: Launch<'_>,
    dialect: Arc<dyn Dialect>,
    dir: &Path,
    read: impl AsyncFnOnce(Value, &Client, &mut Commands) -> Result<T>,
) -> Result<T> {
    let translator = Translator::new(dialect, PermissionMode::Plan, folder(dir)?);
    let mut commands = translator.commands();
    // Kept until the end: without a listener the connection closes.
    let (connection, _events) = Connection::open(launch, dir, translator).await?;
    let params = json!({ "cwd": dir, "mcpServers": [] });
    let client = &connection.client;
    let asked = match client.request("session/new", params).await {
        Ok(opened) => {
            let session = opened.get("sessionId").cloned();
            let asked = read(opened, client, &mut commands).await;
            if connection.deletes {
                // Best effort: it would only be an empty conversation in the user's history.
                let params = json!({ "sessionId": session });
                let _ = client.request("session/delete", params).await;
            }
            asked
        }
        Err(error) => Err(error),
    };
    connection.stop().await?;
    asked
}

type Commands = tokio::sync::watch::Receiver<Option<Vec<SlashCommand>>>;

/// What the user can choose for a session, asked without sending a message to a model.
///
/// # Errors
///
/// Fails if the CLI is not installed, nobody is signed in, or it does not answer.
pub async fn settings(
    launch: Launch<'_>,
    dialect: Arc<dyn Dialect>,
    dir: &Path,
) -> Result<Settings> {
    ask(launch, dialect, dir, async |opened, _, _| {
        Ok(Settings::read(opened))
    })
    .await
}

/// The models the user can choose and the efforts each one accepts, for a CLI that only says those
/// of the current model. Asked without sending a message to a model.
///
/// # Errors
///
/// As [`settings`].
pub async fn efforts(
    launch: Launch<'_>,
    dialect: Arc<dyn Dialect>,
    dir: &Path,
) -> Result<Vec<(Choice, Vec<Choice>)>> {
    ask(launch, dialect, dir, async |opened, client, _| {
        let session = opened.get("sessionId").cloned();
        let settings = Settings::read(opened);
        let mut found = Vec::with_capacity(settings.models.len());
        for model in &settings.models {
            let option = settings.model_option(&model.id);
            let params = json!({ "sessionId": session, "configId": option, "value": model.id });
            let changed = client.request("session/set_config_option", params).await?;
            found.push((model.clone(), Settings::read(changed).efforts));
        }
        Ok(found)
    })
    .await
}

/// What the user can call with `/` in a folder.
///
/// # Errors
///
/// As [`settings`].
pub async fn commands(
    launch: Launch<'_>,
    dialect: Arc<dyn Dialect>,
    dir: &Path,
) -> Result<Vec<SlashCommand>> {
    ask(launch, dialect, dir, async |_, _, commands| {
        let said = timeout(COMMANDS_TIMEOUT, commands.wait_for(Option::is_some)).await;
        let said = said
            .map_err(|_| Error::Timeout)?
            .map_err(|_| Error::SessionClosed)?;
        Ok(said.clone().unwrap_or_default())
    })
    .await
}

struct Handle {
    connection: Connection,
    session: String,
    pending: Pending,
    /// The CLI refuses a message while it waits for the user.
    holds: bool,
}

impl SessionHandle for Handle {
    fn send<'a>(&'a self, prompt: &'a Prompt) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let mut blocks = Vec::with_capacity(1 + prompt.images().len());
            if !prompt.text.is_empty() || prompt.images().is_empty() {
                blocks.push(json!({ "type": "text", "text": prompt.text }));
            }
            blocks.extend(prompt.images().iter().map(|image| {
                json!({
                    "type": "image",
                    "mimeType": image.kind().mime(),
                    "data": image.to_base64(),
                })
            }));
            let params = json!({ "sessionId": self.session, "prompt": blocks });
            // Also while others are held, so they keep their order.
            if self.holds && (!self.pending.is_empty() || self.connection.client.holds()) {
                return self.connection.client.hold(params, prompt.id);
            }
            self.connection.client.prompt(params, prompt.id).await
        })
    }

    fn respond<'a>(
        &'a self,
        request: &'a PermissionId,
        decision: PermissionDecision,
    ) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let answer = self
                .pending
                .decide(request, decision)
                .ok_or(Error::UnknownPermissionRequest)?;
            self.connection.client.write(&answer).await
        })
    }

    fn answer<'a>(
        &'a self,
        request: &'a QuestionId,
        reply: &'a QuestionReply,
    ) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let answer = self
                .pending
                .reply(request, reply)
                .ok_or(Error::UnknownQuestionRequest)?;
            self.connection.client.write(&answer).await
        })
    }

    fn stop(&self) -> DriverFuture<'_, ()> {
        Box::pin(self.connection.stop())
    }
}
