//! Remembering what a CLI is running while it lives. A CLI that dies by itself leaves those
//! processes to the system, and the ones in another process group cannot be found afterwards.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use tokio::{runtime::Handle, task::JoinHandle, time::sleep};

/// How often the processes of a CLI are looked at. Shorter commands end by themselves soon.
const EVERY: Duration = Duration::from_secs(1);

/// A process, told apart from a later one that gets the same id by when it started.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Seen {
    pid: libc::pid_t,
    born: (u64, u64),
}

/// The processes below a CLI, as they were the last time it was alive.
pub(crate) struct Tracker {
    seen: Arc<Mutex<Vec<Seen>>>,
    task: Option<JoinHandle<()>>,
}

impl Tracker {
    /// Watches what is below `root` until it exits or this is dropped. Without a runtime there is
    /// nothing to watch with.
    pub(crate) fn new(root: Option<libc::pid_t>) -> Self {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        let task = root.zip(Handle::try_current().ok()).map(|(root, runtime)| {
            runtime.spawn(async move {
                loop {
                    sleep(EVERY).await;
                    let found = below(root);
                    // Asked after looking: once it has exited, its processes are not below it
                    // anymore, and what was seen before is what has to be kept.
                    if born(root).is_none() {
                        return;
                    }
                    *kept.lock().unwrap_or_else(PoisonError::into_inner) = found;
                }
            })
        });
        Self { seen, task }
    }

    /// The processes seen last that are still running, with what they have started since.
    pub(crate) fn still_running(&self) -> Vec<libc::pid_t> {
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let mut running = Vec::new();
        for process in seen.iter() {
            // Another process may have the id by now.
            if born(process.pid) == Some(process.born) {
                running.push(process.pid);
                running.extend(below(process.pid).iter().map(|child| child.pid));
            }
        }
        running
    }
}

impl Drop for Tracker {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

/// Every running process below `root`.
fn below(root: libc::pid_t) -> Vec<Seen> {
    let mut found: Vec<Seen> = Vec::new();
    let mut parent = root;
    let mut next = 0;
    loop {
        for pid in children(parent) {
            if let Some(born) = born(pid)
                && !found.iter().any(|seen| seen.pid == pid)
            {
                found.push(Seen { pid, born });
            }
        }
        let Some(seen) = found.get(next) else {
            return found;
        };
        parent = seen.pid;
        next += 1;
    }
}

/// How many children of one process are looked at.
#[cfg(target_os = "macos")]
const CHILDREN: usize = 256;

#[cfg(target_os = "macos")]
fn children(parent: libc::pid_t) -> Vec<libc::pid_t> {
    let mut pids: [libc::pid_t; CHILDREN] = [0; CHILDREN];
    let size = libc::c_int::try_from(size_of_val(&pids)).unwrap_or_default();
    // SAFETY: the buffer is writable for the size given, and the call writes no further.
    unsafe {
        libc::proc_listchildpids(parent, pids.as_mut_ptr().cast(), size);
    }
    // What the call returns is a count or a size depending on the system, so the zeros tell.
    pids.into_iter().filter(|pid| *pid > 0).collect()
}

/// When a running process started. `None` once it has exited.
#[cfg(target_os = "macos")]
fn born(pid: libc::pid_t) -> Option<(u64, u64)> {
    // SAFETY: the struct holds only integers and arrays of them, for which zero is valid.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = libc::c_int::try_from(size_of::<libc::proc_bsdinfo>()).ok()?;
    // SAFETY: `info` is writable for `size` bytes, its own size.
    let read =
        unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size) };
    (read == size && info.pbi_status != libc::SZOMB)
        .then_some((info.pbi_start_tvsec, info.pbi_start_tvusec))
}

#[cfg(target_os = "linux")]
fn children(parent: libc::pid_t) -> Vec<libc::pid_t> {
    // Each thread lists the processes it started itself.
    let Ok(threads) = std::fs::read_dir(format!("/proc/{parent}/task")) else {
        return Vec::new();
    };
    threads
        .filter_map(|thread| std::fs::read_to_string(thread.ok()?.path().join("children")).ok())
        .flat_map(|list| {
            list.split_whitespace()
                .filter_map(|pid| pid.parse().ok())
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn born(pid: libc::pid_t) -> Option<(u64, u64)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The name before may hold spaces and parentheses.
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    // The start time is the 22nd field of the line; the state, the 3rd, was just read.
    Some((fields.nth(18)?.parse().ok()?, 0))
}

/// Other systems have no cheap way to ask: only what is found when closing is ended.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn children(_parent: libc::pid_t) -> Vec<libc::pid_t> {
    Vec::new()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn born(_pid: libc::pid_t) -> Option<(u64, u64)> {
    None
}
