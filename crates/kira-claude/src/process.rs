//! Runs the CLI process of one session and guarantees it does not outlive it.
//!
//! A supervisor task owns the process. It ends it when the session is stopped,
//! when the handle is dropped, or when the process exits by itself.

use std::{path::Path, process::Stdio, time::Duration};

use kira_core::{
    AgentEvent, AgentSession, DriverFuture, EVENT_BUFFER, Error, PermissionDecision, PermissionId,
    Prompt, Result, SessionHandle, SubagentId, hide_console,
};
use serde_json::json;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    sync::{Mutex, mpsc, oneshot},
    task::JoinHandle,
    time::timeout,
};

use crate::{
    base64,
    parser::{self, Parser, PendingInputs},
    spawn_error,
};

/// Longer lines are dropped, so a runaway output cannot exhaust memory.
const MAX_LINE_BYTES: u64 = 32 * 1024 * 1024;
/// Capacity kept between lines; a larger buffer is released after use.
const KEPT_LINE_BYTES: usize = 1024 * 1024;
const STDERR_TAIL_BYTES: usize = 4 * 1024;
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
const EXIT_GRACE: Duration = Duration::from_secs(3);

/// Starts the CLI in `working_dir`.
pub(crate) fn spawn(
    program: &Path,
    arguments: &[String],
    working_dir: &Path,
    parser: Parser,
) -> Result<AgentSession> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(working_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    hide_console(command.as_std_mut());
    // Its own process group, so the tools it runs can be ended with it.
    #[cfg(unix)]
    command.process_group(0);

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
    let task = tokio::spawn(supervise(tree, stdout, stderr, parser, sender, stopped));

    Ok(AgentSession {
        handle: Box::new(Handle {
            stdin: Mutex::new(Some(stdin)),
            pending,
            supervisor: Mutex::new(Some((stop, task))),
        }),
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
    /// Writes one JSON message to the CLI.
    async fn write(&self, message: serde_json::Value) -> Result<()> {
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
                        "data": base64::encode(image.data()),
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
            let input = parser::lock(&self.pending)
                .remove(request.as_str())
                .ok_or(Error::UnknownPermissionRequest)?;
            let answer = match decision {
                // The session manager has already turned "always" into a plain allow.
                PermissionDecision::Allow | PermissionDecision::AllowAlways => {
                    json!({ "behavior": "allow", "updatedInput": input })
                }
                PermissionDecision::Deny => {
                    json!({ "behavior": "deny", "message": "The user denied this action." })
                }
            };
            self.write(json!({
                "type": "control_response",
                "response": {
                    "subtype": "success",
                    "request_id": request.as_str(),
                    "response": answer,
                },
            }))
            .await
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

async fn supervise(
    mut tree: ProcessTree,
    stdout: ChildStdout,
    stderr: ChildStderr,
    mut parser: Parser,
    events: mpsc::Sender<AgentEvent>,
    stopped: oneshot::Receiver<()>,
) {
    let errors = tokio::spawn(tail(stderr));
    let ended_by_itself = tokio::select! {
        _ = stopped => false,
        () = forward(stdout, &mut parser, &events) => true,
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

/// Drains stderr, so the process never blocks on it, keeping only the end.
async fn tail(mut stderr: ChildStderr) -> String {
    let mut kept = Vec::new();
    let mut chunk = [0; 1024];
    while let Ok(read @ 1..) = stderr.read(&mut chunk).await {
        kept.extend_from_slice(&chunk[..read]);
        let excess = kept.len().saturating_sub(STDERR_TAIL_BYTES);
        kept.drain(..excess);
    }
    String::from_utf8_lossy(&kept).into_owned()
}

/// The CLI and everything it started. Dropping it kills them all, which covers
/// the runtime shutting down while a session is open.
pub(crate) struct ProcessTree {
    pub(crate) child: Child,
    #[cfg(unix)]
    group: Option<libc::pid_t>,
    /// Descendants seen while the CLI was alive. Some leave its process group (a subagent's
    /// shell does), so the group signal alone would miss them and, once the CLI exits, nobody
    /// could find them again.
    #[cfg(unix)]
    descendants: Vec<libc::pid_t>,
}

impl ProcessTree {
    pub(crate) fn new(child: Child) -> Self {
        Self {
            #[cfg(unix)]
            group: child.id().and_then(|id| libc::pid_t::try_from(id).ok()),
            #[cfg(unix)]
            descendants: Vec::new(),
            child,
        }
    }

    /// Asks politely, then kills whatever is left.
    async fn shut_down(&mut self) {
        #[cfg(unix)]
        {
            if let Some(root) = self.group {
                // Before the CLI exits: afterwards its children are adopted and cannot be found.
                let found = tokio::task::spawn_blocking(move || descendants_of(root)).await;
                self.descendants = found.unwrap_or_default();
            }
            self.signal(libc::SIGTERM);
        }
        #[cfg(not(unix))]
        self.kill();

        let _ = timeout(EXIT_GRACE, self.child.wait()).await;
        self.kill();
        let _ = self.child.wait().await;
    }

    fn kill(&mut self) {
        #[cfg(unix)]
        {
            if let Some(root) = self.group {
                // The CLI may have started more since the last look.
                for pid in descendants_of(root) {
                    if !self.descendants.contains(&pid) {
                        self.descendants.push(pid);
                    }
                }
            }
            for pid in self.descendants.drain(..) {
                // SAFETY: `kill` only sends a signal and touches no memory.
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
            self.signal(libc::SIGKILL);
            // Forget the group: its id may be reused once it is empty.
            self.group = None;
        }
        // Must run while the CLI is alive: Windows finds descendants through it.
        #[cfg(windows)]
        if let Some(id) = self.child.id() {
            let mut command = std::process::Command::new("taskkill");
            command
                .args(["/T", "/F", "/PID", &id.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            hide_console(&mut command);
            let _ = command.status();
        }
        // Fails only if the process already exited.
        let _ = self.child.start_kill();
    }

    #[cfg(unix)]
    fn signal(&self, signal: libc::c_int) {
        if let Some(group) = self.group {
            // SAFETY: `killpg` only sends a signal and touches no memory.
            // `group` is the id of a group this process created.
            unsafe {
                libc::killpg(group, signal);
            }
        }
    }
}

/// Every process below `root`, found through the parent of each one. Empty if the process list
/// cannot be read: the group signal still reaches most of them.
#[cfg(unix)]
fn descendants_of(root: libc::pid_t) -> Vec<libc::pid_t> {
    let Ok(output) = std::process::Command::new("ps")
        .args(["-axo", "pid=,ppid="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let pairs: Vec<(libc::pid_t, libc::pid_t)> = text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
        })
        .collect();
    let mut found = vec![root];
    let mut next = 0;
    while let Some(&parent) = found.get(next) {
        next += 1;
        let children: Vec<_> = pairs
            .iter()
            .filter(|(pid, ppid)| *ppid == parent && !found.contains(pid))
            .map(|(pid, _)| *pid)
            .collect();
        found.extend(children);
    }
    found.remove(0);
    found
}

impl Drop for ProcessTree {
    fn drop(&mut self) {
        self.kill();
    }
}
