//! Runs the CLI process of one session and guarantees it does not outlive it.
//!
//! A supervisor task owns the process. It ends it when the session is stopped,
//! when the handle is dropped, or when the process exits by itself.

use std::{path::Path, pin::pin, time::Duration};

use kira_core::{
    AgentEvent, AgentSession, DriverFuture, EVENT_BUFFER, EXIT_GRACE, Error, PermissionDecision,
    PermissionId, ProcessTree, Prompt, QuestionId, QuestionReply, Result, SessionHandle,
    SubagentId, TOOL_SERVER, ToolServer, agent_command, tail,
};
use serde_json::{Map, Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{ChildStderr, ChildStdin, ChildStdout},
    sync::{Mutex, mpsc, oneshot},
    task::JoinHandle,
    time::timeout,
};

use crate::{
    parser::{self, Parser, Pending, PendingInputs},
    spawn_error,
};

/// Longer lines are dropped, so a runaway output cannot exhaust memory.
const MAX_LINE_BYTES: u64 = 32 * 1024 * 1024;
/// Capacity kept between lines; a larger buffer is released after use.
const KEPT_LINE_BYTES: usize = 1024 * 1024;
/// How long to go on reading once the process is gone.
const LAST_OUTPUT: Duration = Duration::from_millis(500);
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the CLI gets to connect to Kira's tools.
const TOOLS_TIMEOUT: Duration = Duration::from_secs(10);

/// Starts the CLI in `working_dir`, with Kira's tools if there are any.
pub(crate) async fn spawn(
    program: &Path,
    arguments: &[String],
    working_dir: &Path,
    mut parser: Parser,
    tools: Option<&ToolServer>,
) -> Result<AgentSession> {
    let mut command = agent_command(program, working_dir).await;
    command.args(arguments);
    let mut tree = ProcessTree::new(command.spawn().map_err(spawn_error)?);
    let (Some(stdin), Some(stdout), Some(stderr)) = (
        tree.child.stdin.take(),
        tree.child.stdout.take(),
        tree.child.stderr.take(),
    ) else {
        return Err(Error::SessionClosed);
    };

    let (sender, events) = mpsc::channel(EVENT_BUFFER);
    let (stop, stopped) = oneshot::channel();
    let pending = parser.pending_inputs();
    let tools = tools.map(|tools| (tools, parser.expect_tools()));
    let task = tokio::spawn(supervise(tree, stdout, stderr, parser, sender, stopped));
    let handle = Handle {
        stdin: Mutex::new(Some(stdin)),
        pending,
        supervisor: Mutex::new(Some((stop, task))),
    };
    if let Some((tools, added)) = tools {
        // Before the first message, whose turn would miss them. A session without them is still
        // useful, and if the CLI ended its events say why.
        let _ = timeout(TOOLS_TIMEOUT, async {
            handle.add_tools(tools).await?;
            added.await.map_err(|_| Error::SessionClosed)
        })
        .await;
    }
    Ok(AgentSession {
        handle: Box::new(handle),
        events,
    })
}

struct Handle {
    stdin: Mutex<Option<ChildStdin>>,
    pending: PendingInputs,
    /// Dropping the sender also stops the session.
    supervisor: Mutex<Option<(oneshot::Sender<()>, JoinHandle<()>)>>,
}

impl Handle {
    /// Adds Kira's tools to the MCP servers of the user, for this process only.
    async fn add_tools(&self, tools: &ToolServer) -> Result<()> {
        let server = json!({
            "type": "http",
            "url": tools.url,
            "headers": { "Authorization": format!("Bearer {}", tools.token) },
        });
        self.write(json!({
            "type": "control_request",
            "request_id": parser::TOOLS_REQUEST,
            "request": { "subtype": "mcp_set_servers", "servers": { TOOL_SERVER: server } },
        }))
        .await
    }

    /// Tells the CLI what to do with a tool it asked about.
    async fn decide(&self, request_id: &str, decision: Value) -> Result<()> {
        self.write(json!({
            "type": "control_response",
            "response": {
                "subtype": "success",
                "request_id": request_id,
                "response": decision,
            },
        }))
        .await
    }

    /// Writes one JSON message to the CLI.
    async fn write(&self, message: Value) -> Result<()> {
        let mut line = message.to_string();
        line.push('\n');

        let mut stdin = self.stdin.lock().await;
        let pipe = stdin.as_mut().ok_or(Error::SessionClosed)?;
        timeout(WRITE_TIMEOUT, async {
            pipe.write_all(line.as_bytes()).await?;
            pipe.flush().await
        })
        .await
        .map_err(|_| Error::Timeout)?
        .map_err(|_| Error::SessionClosed)
    }
}

impl SessionHandle for Handle {
    fn send<'a>(&'a self, prompt: &'a Prompt) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let images = prompt.images().iter().map(|image| {
                json!({
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": image.kind().mime(),
                        "data": image.to_base64(),
                    },
                })
            });
            // The API rejects empty text, which an image alone would have.
            let text = (!prompt.text.is_empty() || prompt.images().is_empty())
                .then(|| json!({ "type": "text", "text": prompt.text }));
            let content: Vec<_> = text.into_iter().chain(images).collect();
            let mut message = json!({
                "type": "user",
                "message": { "role": "user", "content": content },
                // The CLI counts only these among the messages waiting for a turn.
                "origin": { "kind": "human" },
            });
            if let Some(id) = prompt.id {
                message["uuid"] = parser::prompt_uuid(id).into();
            }
            self.write(message).await
        })
    }

    fn respond<'a>(
        &'a self,
        request: &'a PermissionId,
        decision: PermissionDecision,
    ) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let pending = parser::lock(&self.pending).remove(request.as_str());
            let Some(Pending::Permission(input)) = pending else {
                return Err(Error::UnknownPermissionRequest);
            };
            let answer = match decision {
                // The session manager has already turned "always" into a plain allow.
                PermissionDecision::Allow | PermissionDecision::AllowAlways => {
                    json!({ "behavior": "allow", "updatedInput": input })
                }
                PermissionDecision::Deny => {
                    json!({ "behavior": "deny", "message": "The user denied this action." })
                }
            };
            self.decide(request.as_str(), answer).await
        })
    }

    fn answer<'a>(
        &'a self,
        request: &'a QuestionId,
        reply: &'a QuestionReply,
    ) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let pending = parser::lock(&self.pending).remove(request.as_str());
            let Some(Pending::Questions(input)) = pending else {
                return Err(Error::UnknownQuestionRequest);
            };
            let decision = match reply {
                QuestionReply::Answered { answers } => {
                    json!({ "behavior": "allow", "updatedInput": with_answers(input, answers) })
                }
                QuestionReply::Declined => json!({
                    "behavior": "deny",
                    "message": "The user chose not to answer. Continue without the answers.",
                }),
            };
            self.decide(request.as_str(), decision).await
        })
    }

    fn stop_subagent<'a>(&'a self, id: &'a SubagentId) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            self.write(json!({
                "type": "control_request",
                "request_id": format!("kira-stop-{}", id.as_str()),
                "request": { "subtype": "stop_task", "task_id": id.as_str() },
            }))
            .await
        })
    }

    fn stop(&self) -> DriverFuture<'_, ()> {
        Box::pin(async {
            if let Some((stop, task)) = self.supervisor.lock().await.take() {
                // Fails only if the process already ended.
                let _ = stop.send(());
                task.await
                    .map_err(|error| Error::Io(std::io::Error::other(error)))?;
            }
            self.stdin.lock().await.take();
            Ok(())
        })
    }
}

/// The questions with the answers added the way the CLI expects them: by the question's text,
/// several joined by commas.
fn with_answers(mut input: Value, answers: &[Vec<String>]) -> Value {
    let questions = input["questions"].as_array();
    let by_question: Map<_, _> = questions
        .into_iter()
        .flatten()
        .filter_map(|question| question["question"].as_str())
        .zip(answers)
        .filter(|(_, answer)| !answer.is_empty())
        .map(|(question, answer)| (question.to_owned(), answer.join(", ").into()))
        .collect();
    input["answers"] = by_question.into();
    input
}

async fn supervise(
    mut tree: ProcessTree,
    stdout: ChildStdout,
    stderr: ChildStderr,
    mut parser: Parser,
    events: mpsc::Sender<AgentEvent>,
    stopped: oneshot::Receiver<()>,
) {
    let errors = tokio::spawn(tail(stderr));
    let ended_by_itself = {
        let mut reading = pin!(forward(stdout, &mut parser, &events));
        tokio::select! {
            _ = stopped => false,
            () = &mut reading => true,
            // Something it started may keep the output open for long after it is gone, so this
            // only waits for what it had already written.
            _ = tree.child.wait() => {
                let _ = timeout(LAST_OUTPUT, reading).await;
                true
            }
        }
    };
    let status = if ended_by_itself {
        timeout(EXIT_GRACE, tree.child.wait()).await.ok()
    } else {
        None
    };
    tree.shut_down().await;

    if let Some(Ok(status)) = status
        && !status.success()
    {
        let detail = timeout(EXIT_GRACE, errors)
            .await
            .ok()
            .and_then(|joined| joined.ok())
            .unwrap_or_default();
        let message = format!("The agent exited ({status}). {}", detail.trim());
        // The reader may be gone, in which case nobody needs to know.
        let _ = events.send(AgentEvent::Failed { message }).await;
    } else {
        errors.abort();
    }
}

/// Reads output until the process closes it or nobody is listening.
async fn forward(stdout: ChildStdout, parser: &mut Parser, events: &mpsc::Sender<AgentEvent>) {
    let mut reader = BufReader::new(stdout);
    let mut line = Vec::new();
    loop {
        line.clear();
        line.shrink_to(KEPT_LINE_BYTES);
        let mut limited = (&mut reader).take(MAX_LINE_BYTES);
        match limited.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        for event in parser.parse(&line) {
            if events.send(event).await.is_err() {
                return;
            }
        }
    }
}
