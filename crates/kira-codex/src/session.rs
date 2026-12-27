//! One conversation with the agent.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use kira_core::{
    AgentSession, DriverFuture, Error, PermissionDecision, PermissionId, PermissionMode, Prompt,
    ProviderId, QuestionId, QuestionReply, Result, ResumeToken, SessionConfig, SessionHandle,
    SubagentId, TOOL_SERVER,
};
use serde::{Deserialize, de::IgnoredAny};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use crate::{
    EFFORTS, PROVIDER,
    approval::Pending,
    catalog::{self, COMPACT},
    connection::Connection,
    parser::{Parser, Turns, prompt_name},
    read,
};

/// The account itself is none of Kira's business, only whether there is one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    account: Option<IgnoredAny>,
    requires_openai_auth: bool,
}

/// How the CLI opened the conversation.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    thread: Thread,
    approval_policy: Value,
    approvals_reviewer: String,
    sandbox: Sandbox,
}

#[derive(Deserialize)]
struct Thread {
    id: String,
}

#[derive(Deserialize)]
struct Sandbox {
    #[serde(rename = "type")]
    kind: String,
}

/// When the CLI asks. The sandbox is always read-only: the agent can only change something by
/// asking, and [`Approvals`](crate::approval::Approvals) decides who answers.
fn approval_policy(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Ask | PermissionMode::AcceptEdits => "on-request",
        PermissionMode::Plan => "never",
    }
}

/// Tells the agent what it can do. Without this it takes the read-only sandbox for a refusal and
/// gives up, and after planning it goes on refusing to change anything. It is a message of the
/// conversation, not a setting, so it does not replace the user's own instructions.
fn mode_message(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Ask => {
            "Permission mode is now: ask. It replaces any earlier permission mode. The sandbox is \
             read-only, but the user can approve changes. When a task needs a change, make it: \
             edit files with the patch tool, and run commands that write or need the network with \
             escalated sandbox permissions from the first try. The user is asked to approve each \
             one, and a refusal is only about that one. Do not refuse or stop because the sandbox \
             is read-only: if it blocks a command, run it again with escalated permissions. \
             Commands that only read need no escalation."
        }
        PermissionMode::AcceptEdits => {
            "Permission mode is now: accept edits. It replaces any earlier permission mode. The \
             sandbox is read-only, but the user can approve changes. When a task needs a change, \
             make it: edit files with the patch tool, which needs no approval inside the project, \
             and run commands that write or need the network, even simple ones such as `touch` or \
             `mkdir`, with escalated sandbox permissions from the first try. The user is asked to \
             approve each command, and a refusal is only about that one. Do not refuse or stop \
             because the sandbox is read-only: if it blocks a command, run it again with escalated \
             permissions. Commands that only read need no escalation."
        }
        PermissionMode::Plan => {
            "Permission mode is now: plan. It replaces any earlier permission mode. Read what you \
             need and propose what you would change. Do not try to change anything: every change \
             is refused."
        }
    }
}

/// Starts the CLI and opens a new conversation, or an earlier one.
pub(crate) async fn open(
    program: &Path,
    config: &SessionConfig,
    resume: Option<&ResumeToken>,
) -> Result<AgentSession> {
    let mode = config.permission_mode;
    let parser = Parser::new(mode, config.working_dir.clone())?;
    let (pending, turns) = (parser.pending(), parser.turns());
    let (connection, events) = Connection::open(program, &config.working_dir, parser).await?;
    let client = &connection.client;

    let account: Account = read(client.request("account/read", json!({})).await?)?;
    if account.account.is_none() && account.requires_openai_auth {
        return Err(Error::NotAuthenticated {
            provider: ProviderId::new(PROVIDER),
        });
    }

    let (method, params) = thread_request(config, resume);
    let opened: Opened = read(client.request(method, params).await?)?;
    // A managed configuration can overrule what was asked for. Better no session than one with
    // more freedom than the user chose.
    if opened.approval_policy != approval_policy(mode)
        || opened.approvals_reviewer != "user"
        || opened.sandbox.kind != "readOnly"
    {
        return Err(Error::UnsupportedPermissionMode(mode));
    }
    let thread = opened.thread.id;
    let message = json!({
        "type": "message",
        "role": "developer",
        "content": [{ "type": "input_text", "text": mode_message(mode) }],
    });
    let items = json!({ "threadId": thread, "items": [message] });
    client.request("thread/inject_items", items).await?;
    // The answer becomes an event. An account without limits gives an error, which is fine.
    let _ = client.request("account/rateLimits/read", Value::Null).await;

    Ok(AgentSession {
        handle: Box::new(Handle {
            connection,
            thread,
            working_dir: config.working_dir.clone(),
            pending,
            turns,
        }),
        events,
    })
}

fn thread_request(config: &SessionConfig, resume: Option<&ResumeToken>) -> (&'static str, Value) {
    // Shows what the agent is thinking, which the CLI leaves out by default.
    let mut settings = json!({ "model_reasoning_summary": "auto" });
    let effort = EFFORTS
        .iter()
        .find(|(effort, _)| Some(*effort) == config.effort);
    if let Some((_, name)) = effort {
        settings["model_reasoning_effort"] = (*name).into();
    }
    if let Some(tools) = &config.tools {
        // Added to the user's own servers, for this conversation only.
        settings[format!("mcp_servers.{TOOL_SERVER}")] = json!({
            "url": tools.url,
            "http_headers": { "Authorization": format!("Bearer {}", tools.token) },
        });
    }
    let mut params = json!({
        "model": config.model,
        "cwd": config.working_dir,
        "sandbox": "read-only",
        "approvalPolicy": approval_policy(config.permission_mode),
        "approvalsReviewer": "user",
        "config": settings,
    });
    let Some(token) = resume else {
        return ("thread/start", params);
    };
    params["threadId"] = token.as_str().into();
    // Kira has the history.
    params["excludeTurns"] = true.into();
    ("thread/resume", params)
}

struct Handle {
    connection: Connection,
    thread: String,
    working_dir: PathBuf,
    pending: Pending,
    turns: Turns,
}

impl Handle {
    /// The text and, if it calls a skill with `/`, the skill.
    async fn text_input(&self, text: &str) -> Result<Vec<Value>> {
        let as_text = |text: &str| json!({ "type": "text", "text": text, "text_elements": [] });
        let Some(call) = text.strip_prefix('/') else {
            return Ok(vec![as_text(text)]);
        };
        let name = call.split_whitespace().next().unwrap_or_default();
        let skills = catalog::skills(&self.connection.client, &self.working_dir).await?;
        // Anything else that starts with a slash is text, such as a path.
        let Some(skill) = skills.into_iter().find(|skill| skill.name == name) else {
            return Ok(vec![as_text(text)]);
        };
        Ok(vec![
            // The CLI's own mark for a skill.
            as_text(&format!("${call}")),
            json!({ "type": "skill", "name": skill.name, "path": skill.path }),
        ])
    }
}

impl SessionHandle for Handle {
    fn send<'a>(&'a self, prompt: &'a Prompt) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let client = &self.connection.client;
            if prompt.images().is_empty() && prompt.text.trim().strip_prefix('/') == Some(COMPACT) {
                let thread = json!({ "threadId": self.thread });
                client.request("thread/compact/start", thread).await?;
                return Ok(());
            }
            let mut input = Vec::with_capacity(1 + prompt.images().len());
            if !prompt.text.is_empty() || prompt.images().is_empty() {
                input = self.text_input(&prompt.text).await?;
            }
            input.extend(prompt.images().iter().map(|image| {
                let url = format!("data:{};base64,{}", image.kind().mime(), image.to_base64());
                json!({ "type": "image", "url": url })
            }));
            let mut params = json!({ "threadId": self.thread, "input": input });
            if let Some(id) = prompt.id {
                params["clientUserMessageId"] = prompt_name(id).into();
            }
            // During a turn the CLI adds the message to it instead of starting another.
            client.request("turn/start", params).await?;
            Ok(())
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
                .answer(request, decision)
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

    fn stop_subagent<'a>(&'a self, id: &'a SubagentId) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            // One that was just created takes a moment to start working. After that, without a
            // turn there is nothing to stop.
            let working = async {
                loop {
                    if let Some(turn) = self.turns.of(id.as_str()) {
                        return turn;
                    }
                    sleep(Duration::from_millis(50)).await;
                }
            };
            let Ok(turn) = timeout(Duration::from_secs(2), working).await else {
                return Ok(());
            };
            let turn = json!({ "threadId": id, "turnId": turn });
            self.connection
                .client
                .request("turn/interrupt", turn)
                .await?;
            Ok(())
        })
    }

    fn stop(&self) -> DriverFuture<'_, ()> {
        Box::pin(self.connection.stop())
    }
}
