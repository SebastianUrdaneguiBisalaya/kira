//! Running an agent CLI so that nothing it starts outlives Kira.

use std::{path::Path, process::Stdio, time::Duration};

use tokio::{
    io::AsyncReadExt,
    process::{Child, ChildStderr, Command},
    time::timeout,
};

use crate::hide_console;
#[cfg(unix)]
use crate::tracking::Tracker;

const STDERR_TAIL_BYTES: usize = 4 * 1024;
/// How long a CLI gets to exit by itself before it is killed.
pub const EXIT_GRACE: Duration = Duration::from_secs(3);

/// A CLI to run in `working_dir` with its input and output piped, in a process group of its own
/// so the tools it runs can be ended with it, and with the `PATH` of the user's shell. Give what
/// it spawns to [`ProcessTree`].
pub async fn agent_command(program: &Path, working_dir: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(working_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    hide_console(command.as_std_mut());
    #[cfg(unix)]
    {
        command.process_group(0);
        if let Some(path) = crate::agent_path::agent_path().await {
            command.env("PATH", path);
        }
    }
    command
}

/// Drains stderr, so the process never blocks on it, keeping only the end to explain a failure.
pub async fn tail(mut stderr: ChildStderr) -> String {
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
pub struct ProcessTree {
    /// The CLI itself.
    pub child: Child,
    #[cfg(unix)]
    group: Option<libc::pid_t>,
    /// Descendants seen while the CLI was alive. Some leave its process group (a subagent's
    /// shell does), so the group signal alone would miss them and, once the CLI exits, nobody
    /// could find them again.
    #[cfg(unix)]
    descendants: Vec<libc::pid_t>,
    /// What it was running while alive, for when it dies before anyone looks.
    #[cfg(unix)]
    tracker: Tracker,
}

impl ProcessTree {
    /// Takes charge of a CLI started through [`agent_command`].
    pub fn new(child: Child) -> Self {
        #[cfg(unix)]
        let group = child.id().and_then(|id| libc::pid_t::try_from(id).ok());
        Self {
            #[cfg(unix)]
            group,
            #[cfg(unix)]
            descendants: Vec::new(),
            #[cfg(unix)]
            tracker: Tracker::new(group),
            child,
        }
    }

    /// Ends the CLI and its descendants: asks politely, then kills whatever is left.
    pub async fn shut_down(&mut self) {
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
                // The CLI may have started more since the last look, and if it died by itself
                // only the tracker knows what it was running.
                for pid in descendants_of(root)
                    .into_iter()
                    .chain(self.tracker.still_running())
                {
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

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use tokio::{
        io::{AsyncBufReadExt, BufReader},
        time::sleep,
    };

    use super::*;

    fn runs(pid: libc::pid_t) -> bool {
        // SAFETY: signal 0 only asks whether the process exists.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    #[tokio::test]
    async fn ends_what_a_dead_cli_left_in_another_group() {
        // With job control the shell gives what it runs a process group of its own.
        let mut command = agent_command(Path::new("/bin/sh"), Path::new("/")).await;
        command.args(["-c", "set -m; sleep 30 & echo $!; wait"]);
        let mut tree = ProcessTree::new(command.spawn().expect("a shell"));
        let stdout = tree.child.stdout.take().expect("piped");
        let line = BufReader::new(stdout).lines().next_line().await;
        let sleeping: libc::pid_t = line.ok().flatten().expect("a line").parse().expect("an id");
        // SAFETY: `getpgid` only reads.
        let group = unsafe { libc::getpgid(sleeping) };
        assert_eq!(group, sleeping, "not in a group of its own");

        sleep(Duration::from_millis(2500)).await;
        tree.child.kill().await.expect("killed");
        // Long enough to be looked at again, which must not forget it.
        sleep(Duration::from_millis(1500)).await;
        assert!(runs(sleeping), "ended with the CLI");
        tree.shut_down().await;

        // The system takes a moment to remove it.
        for _ in 0..100 {
            if !runs(sleeping) {
                return;
            }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("{sleeping} is still running");
    }
}
