//! One running `codex app-server` and the JSON messages exchanged with it, one per line.
//!
//! A supervisor task owns the process. It ends it when the session is stopped, when the handle
//! is dropped, or when the process exits by itself.

use std::{
    collections::HashMap,
    path::Path,
    pin::pin,
    sync::{
        Arc, Mutex as SyncMutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use kira_core::{
    AgentEvent, EVENT_BUFFER, EXIT_GRACE, Error, ProcessTree, Result, agent_command, tail,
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
    parser::{LimitParams, Output, Parser},
    spawn_error,
};

/// Longer lines are cut, so a runaway output cannot exhaust memory.
const MAX_LINE_BYTES: u64 = 32 * 1024 * 1024;
/// Capacity kept between lines; a larger buffer is released after use.
const KEPT_LINE_BYTES: usize = 1024 * 1024;
/// How long to go on reading once the process is gone.
const LAST_OUTPUT: Duration = Duration::from_millis(500);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

/// Notifications Kira does not use and that can be many.
const UNUSED: [&str; 5] = [
    "item/commandExecution/outputDelta",
    "item/fileChange/outputDelta",
    "item/reasoning/textDelta",
    "turn/diff/updated",
    "turn/plan/updated",
];

/// Sends messages to the CLI and matches its answers to them.
pub(crate) struct Client {
    stdin: Mutex<Option<ChildStdin>>,
    next_id: AtomicU64,
    waiting: SyncMutex<HashMap<u64, oneshot::Sender<Result<Value>>>>,
}

impl Client {
    /// Calls a method and waits for its answer.
    pub(crate) async fn request(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, answer) = oneshot::channel();
        self.waiting().insert(id, sender);
        let answered = async {
            self.write(&json!({ "id": id, "method": method, "params": params }))
                .await?;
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
}

/// A process that has been greeted and can be asked things.
pub(crate) struct Connection {
    pub(crate) client: Arc<Client>,
    /// Dropping the sender also ends the process.
    supervisor: Mutex<Option<(oneshot::Sender<()>, JoinHandle<()>)>>,
}

impl Connection {
    /// Starts the CLI in `working_dir`. What it says goes through `parser` to the receiver.
    pub(crate) async fn open(
        program: &Path,
        working_dir: &Path,
        parser: Parser,
    ) -> Result<(Self, mpsc::Receiver<AgentEvent>)> {
        let mut command = agent_command(program, working_dir).await;
        command.arg("app-server");
        let mut tree = ProcessTree::new(command.spawn().map_err(spawn_error)?);
        let (Some(stdin), Some(stdout), Some(stderr)) = (
            tree.child.stdin.take(),
            tree.child.stdout.take(),
            tree.child.stderr.take(),
        ) else {
            return Err(Error::SessionClosed);
        };
        let client = Arc::new(Client {
            stdin: Mutex::new(Some(stdin)),
            next_id: AtomicU64::new(1),
            waiting: SyncMutex::default(),
        });
        let (sender, mut events) = mpsc::channel(EVENT_BUFFER);
        let (stop, stopped) = oneshot::channel();
        let reader = Reader {
            client: Arc::clone(&client),
            parser,
            events: sender,
        };
        let task = tokio::spawn(supervise(tree, stdout, stderr, reader, stopped));
        let connection = Self {
            client,
            supervisor: Mutex::new(Some((stop, task))),
        };
        match connection.greet().await {
            Ok(()) => Ok((connection, events)),
            // It exited, such as a version without `app-server`: its last words say why.
            Err(Error::SessionClosed) => match timeout(EXIT_GRACE * 3, events.recv()).await {
                Ok(Some(AgentEvent::Failed { message })) => Err(Error::Protocol(message)),
                _ => Err(Error::SessionClosed),
            },
            Err(error) => Err(error),
        }
    }

    async fn greet(&self) -> Result<()> {
        let hello = json!({
            "clientInfo": { "name": "kira", "title": "Kira", "version": env!("CARGO_PKG_VERSION") },
            "capabilities": {
                "experimentalApi": false,
                "requestAttestation": false,
                "optOutNotificationMethods": UNUSED,
            },
        });
        self.client.request("initialize", hello).await?;
        self.client.write(&json!({ "method": "initialized" })).await
    }

    /// Ends the process and everything it started. Stopping twice is not an error.
    pub(crate) async fn stop(&self) -> Result<()> {
        if let Some((stop, task)) = self.supervisor.lock().await.take() {
            // Fails only if the process already ended.
            let _ = stop.send(());
            task.await
                .map_err(|error| Error::Io(std::io::Error::other(error)))?;
        }
        self.client.stdin.lock().await.take();
        Ok(())
    }
}

struct Reader {
    client: Arc<Client>,
    parser: Parser,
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
            match limited.read_until(b'\n', &mut line).await {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let Ok(Envelope { id, method }) = serde_json::from_slice(&line) else {
                continue;
            };
            let Some(method) = method else {
                for event in self.answered(id, &line) {
                    if self.events.send(event).await.is_err() {
                        return;
                    }
                }
                continue;
            };
            for output in self.parser.parse(&method, id, &line) {
                let delivered = match output {
                    Output::Event(event) => self.events.send(event).await.is_ok(),
                    Output::Reply(reply) => self.client.write(&reply).await.is_ok(),
                };
                if !delivered {
                    return;
                }
            }
        }
    }

    /// Hands an answer to whoever asked. Returns the events it also stands for.
    fn answered(&mut self, id: Option<Value>, line: &[u8]) -> Vec<AgentEvent> {
        let Ok(answer) = serde_json::from_slice::<Answer>(line) else {
            return Vec::new();
        };
        // Learned here and not by whoever asked, so that no event can come first.
        if let Some(thread) = answer.result.pointer("/thread/id").and_then(Value::as_str) {
            self.parser.set_thread(thread);
        }
        let limits = LimitParams::deserialize(&answer.result)
            .ok()
            .and_then(|limits| self.parser.limits(limits));
        let waiting = id
            .and_then(|id| id.as_u64())
            .and_then(|id| self.client.waiting().remove(&id));
        if let Some(waiting) = waiting {
            // Fails if whoever asked gave up.
            let _ = waiting.send(match answer.error {
                Some(error) => Err(Error::Protocol(error.message)),
                None => Ok(answer.result),
            });
        }
        limits.unwrap_or_default()
    }
}
