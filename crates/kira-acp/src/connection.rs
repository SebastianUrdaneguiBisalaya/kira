//! One running CLI and the JSON messages exchanged with it, one per line.
//!
//! A supervisor task owns the process. It ends it when the session is stopped, when the handle
//! is dropped, or when the process exits by itself.

use std::{
    collections::HashMap,
    io,
    path::Path,
    pin::pin,
    sync::{
        Arc, Mutex as SyncMutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use kira_core::{
    AgentEvent, EVENT_BUFFER, EXIT_GRACE, Error, ProcessTree, ProviderId, Result, agent_command,
    tail,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{ChildStderr, ChildStdin, ChildStdout},
    sync::{Mutex, mpsc, oneshot},
    task::JoinHandle,
    time::timeout,
};

use crate::{
    Launch,
    translate::{Output, Translator},
    turns::Turns,
};

/// The version of the protocol Kira speaks.
const PROTOCOL: u64 = 1;
/// Longer lines are cut, so a runaway output cannot exhaust memory.
const MAX_LINE_BYTES: u64 = 32 * 1024 * 1024;
/// Capacity kept between lines; a larger buffer is released after use.
const KEPT_LINE_BYTES: usize = 1024 * 1024;
/// How long to go on reading once the process is gone.
const LAST_OUTPUT: Duration = Duration::from_millis(500);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
/// How long an agent that works without a message has to be silent to count as done.
const QUIET: Duration = Duration::from_secs(15);
/// How often a message is offered to a turn that is only starting.
const STEER_AGAIN: Duration = Duration::from_millis(200);
/// The protocol's error for a CLI without an account.
const AUTH_REQUIRED: i64 = -32000;

/// Sends messages to the CLI and matches its answers to them.
pub(crate) struct Client {
    provider: ProviderId,
    stdin: Mutex<Option<ChildStdin>>,
    next_id: AtomicU64,
    waiting: SyncMutex<HashMap<u64, oneshot::Sender<Result<Value>>>>,
    turns: Turns,
    /// The method that adds a message to a turn, if it is not the one that starts it.
    steering: Option<&'static str>,
    /// The messages that wait until the CLI has read an answer of the user, in order.
    held: SyncMutex<Vec<(Value, Option<i64>)>>,
}

/// How many messages are held, at most.
const HELD: usize = 16;

fn request(id: u64, method: &str, params: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

impl Client {
    /// Calls a method and waits for its answer.
    pub(crate) async fn request(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, answer) = oneshot::channel();
        self.waiting().insert(id, sender);
        let answered = async {
            self.write(&request(id, method, &params)).await?;
            timeout(ANSWER_TIMEOUT, answer)
                .await
                .map_err(|_| Error::Timeout)?
                // The process ended without answering.
                .map_err(|_| Error::SessionClosed)?
        }
        .await;
        self.waiting().remove(&id);
        answered
    }

    /// Sends a message for the agent. Its answer comes when the turn ends, as an event.
    pub(crate) async fn prompt(&self, params: Value, prompt: Option<i64>) -> Result<()> {
        if let Some(method) = self.steering {
            let joined = timeout(ANSWER_TIMEOUT, self.steer(method, &params));
            if joined.await.map_err(|_| Error::Timeout)?? {
                self.turns.joined(prompt);
                return Ok(());
            }
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.turns.sent(id, prompt);
        let written = self.write(&request(id, "session/prompt", &params)).await;
        if written.is_err() {
            self.turns.remove(id);
        }
        written
    }

    /// Adds a message to the turn in progress. `false` if there is none any more.
    async fn steer(&self, method: &str, params: &Value) -> Result<bool> {
        while !self.turns.is_idle() {
            let answer = self.request(method, params.clone()).await?;
            if answer.get("outcome").and_then(Value::as_str) == Some("injected") {
                return Ok(true);
            }
            // The CLI has the message that starts the turn but has not started it.
            tokio::time::sleep(STEER_AGAIN).await;
        }
        Ok(false)
    }

    /// Keeps a message for [`release`](Self::release).
    pub(crate) fn hold(&self, params: Value, prompt: Option<i64>) -> Result<()> {
        let mut held = self.held();
        if held.len() == HELD {
            let full = "answer the agent before sending more messages";
            return Err(Error::Protocol(full.to_owned()));
        }
        held.push((params, prompt));
        Ok(())
    }

    /// Whether a message is held.
    pub(crate) fn holds(&self) -> bool {
        !self.held().is_empty()
    }

    /// Sends what was held.
    async fn release(&self) -> Result<()> {
        let held = std::mem::take(&mut *self.held());
        for (params, prompt) in held {
            self.prompt(params, prompt).await?;
        }
        Ok(())
    }

    fn held(&self) -> MutexGuard<'_, Vec<(Value, Option<i64>)>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes one JSON message.
    pub(crate) async fn write(&self, message: &Value) -> Result<()> {
        let mut line = message.to_string();
        line.push('\n');
        let mut stdin = self.stdin.lock().await;
        let pipe = stdin.as_mut().ok_or(Error::SessionClosed)?;
        timeout(ANSWER_TIMEOUT, async {
            pipe.write_all(line.as_bytes()).await?;
            pipe.flush().await
        })
        .await
        .map_err(|_| Error::Timeout)?
        .map_err(|_| Error::SessionClosed)
    }

    fn waiting(&self) -> MutexGuard<'_, HashMap<u64, oneshot::Sender<Result<Value>>>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn error(&self, error: RpcError) -> Error {
        if error.code == AUTH_REQUIRED {
            return Error::NotAuthenticated {
                provider: self.provider.clone(),
            };
        }
        Error::Protocol(error.message)
    }
}

/// A process that has been greeted and can be asked things.
pub(crate) struct Connection {
    pub(crate) client: Arc<Client>,
    /// Whether the CLI can delete a conversation.
    pub(crate) deletes: bool,
    /// Dropping the sender also ends the process.
    supervisor: Mutex<Option<(oneshot::Sender<()>, JoinHandle<()>)>>,
}

impl Connection {
    /// Starts the CLI in `working_dir`. What it says goes through `translator` to the receiver.
    pub(crate) async fn open(
        launch: Launch<'_>,
        working_dir: &Path,
        translator: Translator,
    ) -> Result<(Self, mpsc::Receiver<AgentEvent>)> {
        let mut command = agent_command(launch.program, working_dir).await;
        command.args(launch.args).envs(launch.env.iter().copied());
        let child = command
            .spawn()
            .map_err(|error| spawn_error(launch.program, error))?;
        let mut tree = ProcessTree::new(child);
        let (Some(stdin), Some(stdout), Some(stderr)) = (
            tree.child.stdin.take(),
            tree.child.stdout.take(),
            tree.child.stderr.take(),
        ) else {
            return Err(Error::SessionClosed);
        };
        let client = Arc::new(Client {
            provider: translator.dialect().provider(),
            stdin: Mutex::new(Some(stdin)),
            next_id: AtomicU64::new(1),
            waiting: SyncMutex::default(),
            turns: translator.turns(),
            steering: translator.dialect().steering(),
            held: SyncMutex::default(),
        });
        let extensions = translator.dialect().extensions();
        let (sender, mut events) = mpsc::channel(EVENT_BUFFER);
        let (stop, stopped) = oneshot::channel();
        let reader = Reader {
            client: Arc::clone(&client),
            translator,
            events: sender,
        };
        let task = tokio::spawn(supervise(tree, stdout, stderr, reader, stopped));
        let mut connection = Self {
            client,
            deletes: false,
            supervisor: Mutex::new(Some((stop, task))),
        };
        match connection.greet(extensions).await {
            Ok(deletes) => {
                connection.deletes = deletes;
                Ok((connection, events))
            }
            // It exited, such as a version that does not speak the protocol: its last words say
            // why.
            Err(Error::SessionClosed) => match timeout(EXIT_GRACE * 3, events.recv()).await {
                Ok(Some(AgentEvent::Failed { message })) => Err(Error::Protocol(message)),
                _ => Err(Error::SessionClosed),
            },
            Err(error) => Err(error),
        }
    }

    /// Returns whether the CLI can delete a conversation.
    async fn greet(&self, extensions: Value) -> Result<bool> {
        let mut hello = json!({
            "protocolVersion": PROTOCOL,
            "clientInfo": { "name": "kira", "title": "Kira", "version": env!("CARGO_PKG_VERSION") },
            // The agent works with files and commands by itself. Questions come as forms.
            "clientCapabilities": {
                "fs": { "readTextFile": false, "writeTextFile": false },
                "terminal": false,
                "elicitation": { "form": {} },
            },
        });
        if !extensions.is_null() {
            hello["clientCapabilities"]["_meta"] = extensions;
        }
        let answer = self.client.request("initialize", hello).await?;
        match answer.get("protocolVersion").and_then(Value::as_u64) {
            Some(PROTOCOL) => {
                let delete = answer.pointer("/agentCapabilities/sessionCapabilities/delete");
                Ok(delete.is_some_and(|delete| !delete.is_null()))
            }
            other => Err(Error::Protocol(format!(
                "unsupported protocol version {other:?}"
            ))),
        }
    }

    /// Ends the process and everything it started. Stopping twice is not an error.
    pub(crate) async fn stop(&self) -> Result<()> {
        if let Some((stop, task)) = self.supervisor.lock().await.take() {
            // Fails only if the process already ended.
            let _ = stop.send(());
            task.await
                .map_err(|error| Error::Io(io::Error::other(error)))?;
        }
        self.client.stdin.lock().await.take();
        Ok(())
    }
}

fn spawn_error(program: &Path, error: io::Error) -> Error {
    if error.kind() == io::ErrorKind::NotFound {
        let name = program.file_name().unwrap_or(program.as_os_str());
        return Error::NotInstalled {
            program: name.to_string_lossy().into_owned(),
        };
    }
    Error::Io(error)
}

struct Reader {
    client: Arc<Client>,
    translator: Translator,
    events: mpsc::Sender<AgentEvent>,
}

async fn supervise(
    mut tree: ProcessTree,
    stdout: ChildStdout,
    stderr: ChildStderr,
    mut reader: Reader,
    stopped: oneshot::Receiver<()>,
) {
    let errors = tokio::spawn(tail(stderr));
    let ended_by_itself = {
        let mut reading = pin!(reader.forward(stdout));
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
    // Whoever waits for an answer will not get it.
    reader.client.waiting().clear();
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
        let _ = reader.events.send(AgentEvent::Failed { message }).await;
    } else {
        errors.abort();
    }
}

/// The part of a message that says what it is.
#[derive(Deserialize)]
struct Envelope {
    id: Option<Value>,
    method: Option<String>,
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    result: Value,
    error: Option<RpcError>,
}

#[derive(Deserialize)]
struct RpcError {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: String,
}

impl Reader {
    /// Reads output until the process closes it or nobody is listening.
    async fn forward(&mut self, stdout: ChildStdout) {
        let mut reader = BufReader::new(stdout);
        let mut line = Vec::new();
        loop {
            line.clear();
            line.shrink_to(KEPT_LINE_BYTES);
            let mut limited = (&mut reader).take(MAX_LINE_BYTES);
            let read = if self.translator.works_by_itself() {
                match timeout(QUIET, limited.read_until(b'\n', &mut line)).await {
                    Ok(read) => read,
                    Err(_) => {
                        let outputs = self.translator.quiet();
                        if !self.deliver(outputs).await {
                            return;
                        }
                        // What was already read of the line stays in it.
                        limited.read_until(b'\n', &mut line).await
                    }
                }
            } else {
                limited.read_until(b'\n', &mut line).await
            };
            if matches!(read, Err(_) | Ok(0)) && line.is_empty() {
                return;
            }
            let Ok(Envelope { id, method }) = serde_json::from_slice(&line) else {
                continue;
            };
            let outputs = match method {
                Some(method) => self.translator.parse(&method, id, &line),
                None => self.answered(id, &line),
            };
            if !self.deliver(outputs).await {
                return;
            }
            // The CLI is silent while it waits for the user, so what it says now means that it
            // has read the answer.
            if self.client.holds()
                && self.translator.nothing_asked()
                && self.client.release().await.is_err()
            {
                return;
            }
        }
    }

    /// `false` if nobody is listening.
    async fn deliver(&self, outputs: Vec<Output>) -> bool {
        for output in outputs {
            let delivered = match output {
                Output::Event(event) => self.events.send(event).await.is_ok(),
                Output::Reply(reply) => self.client.write(&reply).await.is_ok(),
            };
            if !delivered {
                return false;
            }
        }
        true
    }

    /// Hands an answer to whoever asked. The one of a message for the agent ends a turn instead.
    fn answered(&mut self, id: Option<Value>, line: &[u8]) -> Vec<Output> {
        let (Some(id), Ok(Answer { result, error })) = (
            id.and_then(|id| id.as_u64()),
            serde_json::from_slice::<Answer>(line),
        ) else {
            return Vec::new();
        };
        let answer = match error {
            Some(error) => Err(self.client.error(error)),
            None => Ok(result),
        };
        let waiting = self.client.waiting().remove(&id);
        let Some(waiting) = waiting else {
            if !self.client.turns.has(id) {
                return Vec::new();
            }
            return self
                .translator
                .answered(id, answer.map_err(|error| error.to_string()));
        };
        // Learned here and not by whoever asked, so that no event can come first.
        if let Ok(answer) = &answer
            && let Some(session) = answer.get("sessionId").and_then(Value::as_str)
        {
            self.translator.set_session(session);
        }
        // Fails if whoever asked gave up.
        let _ = waiting.send(answer);
        Vec::new()
    }
}
