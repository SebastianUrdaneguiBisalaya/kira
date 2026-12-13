//! Runs `git` and `gh` with bounded output, a time limit and no orphan
//! processes.

use std::{ffi::OsStr, path::Path, process::Stdio, time::Duration};

use kira_core::hide_console;
use tokio::{
    io::{self, AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
    time::timeout,
};

use crate::{Error, Result};

/// Output kept from a command; the rest is discarded.
const OUTPUT_LIMIT: usize = 8 * 1024 * 1024;
const ERROR_LIMIT: usize = 8 * 1024;
const TIME_LIMIT: Duration = Duration::from_secs(60);

/// One invocation of `git` or `gh`.
pub(crate) struct Run {
    program: &'static str,
    command: Command,
    input: Option<Vec<u8>>,
    limit: usize,
    keep_end: bool,
    time_limit: Duration,
}

/// What the program answered.
pub(crate) struct Output {
    pub(crate) success: bool,
    pub(crate) code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) truncated: bool,
    stderr: Vec<u8>,
}

impl Output {
    /// Standard output without the trailing newline.
    pub(crate) fn line(&self) -> String {
        String::from_utf8_lossy(&self.stdout).trim_end().to_owned()
    }

    /// The program's explanation of a failure.
    pub(crate) fn error(&self) -> Error {
        // Some refusals, such as an empty commit, are printed to stdout.
        let text = if self.stderr.is_empty() {
            &self.stdout[..self.stdout.len().min(ERROR_LIMIT)]
        } else {
            &self.stderr
        };
        Error::Failed(String::from_utf8_lossy(text).trim().to_owned())
    }
}

impl Run {
    pub(crate) fn git<I, S>(dir: &Path, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = Command::new("git");
        // Paths are file names, never patterns.
        command.arg("--literal-pathspecs").args(args);
        Self::new("git", command, dir)
    }

    pub(crate) fn gh<I, S>(program: &Path, dir: &Path, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = Command::new(program);
        command
            .args(args)
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .env("NO_COLOR", "1")
            // Would query another repository than the one in `dir`.
            .env_remove("GH_REPO");
        Self::new("gh", command, dir)
    }

    fn new(program: &'static str, mut command: Command, dir: &Path) -> Self {
        command
            .current_dir(dir)
            // Stable messages, and fail instead of waiting for a password.
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            // Reading must not lock the index while an agent is using it.
            .env("GIT_OPTIONAL_LOCKS", "0")
            // Inherited values would redirect us to another repository.
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        hide_console(command.as_std_mut());
        // Its own group, so that hooks die with it.
        #[cfg(unix)]
        command.process_group(0);
        Self {
            program,
            command,
            input: None,
            limit: OUTPUT_LIMIT,
            keep_end: false,
            time_limit: TIME_LIMIT,
        }
    }

    pub(crate) fn env(mut self, name: &str, value: impl AsRef<OsStr>) -> Self {
        self.command.env(name, value);
        self
    }

    /// Bytes to write to standard input.
    pub(crate) fn input(mut self, input: Vec<u8>) -> Self {
        self.input = Some(input);
        self
    }

    pub(crate) fn limit(mut self, bytes: usize) -> Self {
        self.limit = bytes;
        self
    }

    /// Keeps the last `bytes` of the output instead of the first ones.
    pub(crate) fn keep_end(mut self, bytes: usize) -> Self {
        self.limit = bytes;
        self.keep_end = true;
        self
    }

    pub(crate) fn time_limit(mut self, time_limit: Duration) -> Self {
        self.time_limit = time_limit;
        self
    }

    /// Runs the command. A non-zero exit is not an error here.
    pub(crate) async fn output(mut self) -> Result<Output> {
        self.command.stdin(if self.input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
        let child = self.command.spawn().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Error::NotInstalled(self.program)
            } else {
                Error::Io(error)
            }
        })?;
        let mut tree = Tree(child);
        let stdin = tree.0.stdin.take();
        let stdout = tree.0.stdout.take();
        let stderr = tree.0.stderr.take();
        let input = self.input.unwrap_or_default();

        let (limit, keep_end) = (self.limit, self.keep_end);
        let finished = timeout(self.time_limit, async {
            let write = async {
                if let Some(mut stdin) = stdin {
                    // Fails if git exits early; its exit status says why.
                    let _ = stdin.write_all(&input).await;
                }
            };
            let (_, stdout, stderr) = tokio::join!(
                write,
                async {
                    if keep_end {
                        read_end(stdout, limit).await
                    } else {
                        read_bounded(stdout, limit).await
                    }
                },
                read_bounded(stderr, ERROR_LIMIT),
            );
            let status = tree.0.wait().await?;
            let (stdout, truncated) = stdout?;
            Ok::<_, Error>(Output {
                success: status.success(),
                code: status.code(),
                stdout,
                truncated,
                stderr: stderr?.0,
            })
        })
        .await;
        finished.map_err(|_| Error::Timeout)?
    }

    /// Runs the command and returns its output if it succeeded.
    pub(crate) async fn run(self) -> Result<Output> {
        let output = self.output().await?;
        if output.success {
            Ok(output)
        } else {
            Err(output.error())
        }
    }
}

/// Keeps the first `limit` bytes and drains the rest, so the program never
/// blocks.
async fn read_bounded(
    pipe: Option<impl AsyncRead + Unpin>,
    limit: usize,
) -> std::io::Result<(Vec<u8>, bool)> {
    let mut kept = Vec::new();
    let Some(mut pipe) = pipe else {
        return Ok((kept, false));
    };
    (&mut pipe)
        .take(limit as u64)
        .read_to_end(&mut kept)
        .await?;
    let discarded = io::copy(&mut pipe, &mut io::sink()).await?;
    Ok((kept, discarded > 0))
}

/// Keeps the last `limit` bytes, never holding much more than that.
async fn read_end(
    pipe: Option<impl AsyncRead + Unpin>,
    limit: usize,
) -> std::io::Result<(Vec<u8>, bool)> {
    let mut kept = Vec::new();
    let mut truncated = false;
    let Some(mut pipe) = pipe else {
        return Ok((kept, truncated));
    };
    let mut chunk = [0; 8 * 1024];
    loop {
        let read = pipe.read(&mut chunk).await?;
        kept.extend_from_slice(&chunk[..read]);
        // Trimmed in batches, so bytes are not moved on every read.
        if kept.len() > 2 * limit || read == 0 && kept.len() > limit {
            kept.drain(..kept.len() - limit);
            truncated = true;
        }
        if read == 0 {
            return Ok((kept, truncated));
        }
    }
}

/// Kills the program and whatever it started if it is dropped before finishing.
struct Tree(Child);

impl Drop for Tree {
    fn drop(&mut self) {
        // `None` once it has been waited for.
        let Some(id) = self.0.id() else {
            return;
        };
        #[cfg(unix)]
        if let Ok(group) = libc::pid_t::try_from(id) {
            // SAFETY: `kill` has no memory safety requirements. The group is
            // the child's own, which exists because it was not reaped yet.
            unsafe {
                libc::kill(-group, libc::SIGKILL);
            }
        }
        #[cfg(windows)]
        {
            let mut command = std::process::Command::new("taskkill");
            command
                .args(["/T", "/F", "/PID", &id.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            hide_console(&mut command);
            let _ = command.status();
        }
    }
}
