//! Ending a terminal's program together with everything it started.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// The program running in a terminal.
pub(crate) struct Process {
    id: Option<u32>,
    /// Set once reaped; its id may then belong to someone else.
    exited: AtomicBool,
}

impl Process {
    pub(crate) fn new(id: Option<u32>) -> Self {
        Self {
            id,
            exited: AtomicBool::new(false),
        }
    }

    pub(crate) fn mark_exited(&self) {
        self.exited.store(true, Ordering::SeqCst);
    }

    fn running_id(&self) -> Option<u32> {
        self.id.filter(|_| !self.exited.load(Ordering::SeqCst))
    }

    /// Hangs up the whole tree, waits up to `grace`, then kills what is left.
    #[cfg(unix)]
    pub(crate) fn terminate(&self, grace: Duration) {
        use std::{thread::sleep, time::Instant};

        let Some(root) = self.running_id() else {
            return;
        };
        // Listed first: children of a dead parent can no longer be traced.
        let mut tree = unix::tree(root);
        if !grace.is_zero() {
            unix::signal(&tree, libc::SIGHUP);
            // A suspended job only reacts once resumed.
            unix::signal(&tree, libc::SIGCONT);
            let deadline = Instant::now() + grace;
            while Instant::now() < deadline && tree.iter().any(|&id| unix::exists(id)) {
                sleep(Duration::from_millis(20));
            }
        }
        // Catches processes started in the meantime.
        if let Some(root) = self.running_id() {
            tree.extend(unix::tree(root));
        }
        unix::signal(&tree, libc::SIGKILL);
    }

    #[cfg(windows)]
    pub(crate) fn terminate(&self, _grace: Duration) {
        if let Some(id) = self.running_id() {
            let mut command = std::process::Command::new("taskkill");
            command
                .args(["/T", "/F", "/PID", &id.to_string()])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            kira_core::hide_console(&mut command);
            let _ = command.status();
        }
    }
}

#[cfg(unix)]
mod unix {
    //! Shells put each job in its own process group, so the tree is found
    //! through parent ids.

    use std::process::Command;

    /// `root` and all its descendants.
    pub(super) fn tree(root: u32) -> Vec<libc::pid_t> {
        let Ok(root) = libc::pid_t::try_from(root) else {
            return Vec::new();
        };
        let listing = Command::new("ps")
            .args(["-A", "-o", "pid=,ppid="])
            .output()
            .map(|output| output.stdout)
            .unwrap_or_default();
        let processes: Vec<(libc::pid_t, libc::pid_t)> = String::from_utf8_lossy(&listing)
            .lines()
            .filter_map(|line| {
                let mut ids = line.split_whitespace().map(str::parse);
                Some((ids.next()?.ok()?, ids.next()?.ok()?))
            })
            .collect();

        let mut tree = vec![root];
        let mut next = 0;
        while let Some(&parent) = tree.get(next) {
            tree.extend(
                processes
                    .iter()
                    .filter(|&&(id, of)| of == parent && id != parent)
                    .map(|&(id, _)| id),
            );
            next += 1;
        }
        tree
    }

    pub(super) fn signal(ids: &[libc::pid_t], signal: libc::c_int) {
        for &id in ids {
            // Zero and negative ids would address whole groups.
            if id > 1 {
                // SAFETY: `kill` has no memory safety requirements.
                unsafe {
                    libc::kill(id, signal);
                }
            }
        }
    }

    pub(super) fn exists(id: libc::pid_t) -> bool {
        // SAFETY: signal 0 only checks that the process exists.
        unsafe { libc::kill(id, 0) == 0 }
    }
}
