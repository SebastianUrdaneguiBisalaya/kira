//! Current branch and uncommitted changes.

use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Repository, Result, run::Run};

/// Most changed files listed at once.
const MAX_FILES: usize = 1000;
/// Larger untracked files are listed without a line count.
const MAX_COUNTED_BYTES: u64 = 1024 * 1024;

/// The state of a working tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Checked out branch, or `None` when on a detached commit.
    pub branch: Option<String>,
    /// Files that differ from the last commit.
    pub changes: Vec<FileChange>,
    /// There are more changes than the ones listed.
    pub truncated: bool,
    /// The branch has at least one commit.
    pub has_commits: bool,
    /// The remote branch this one tracks, such as `origin/main`; `None` if it
    /// was never published.
    pub upstream: Option<String>,
    /// Commits here that the upstream lacks. Zero without an upstream.
    pub ahead: u32,
    /// Commits in the upstream that are not here, as of the last fetch. Zero
    /// without an upstream.
    pub behind: u32,
}

/// One uncommitted file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    /// Path from the top of the working tree.
    pub path: String,
    /// Previous path of a renamed file.
    pub old_path: Option<String>,
    /// What happened to it.
    pub kind: ChangeKind,
    /// Lines added, unknown for binary or very large files.
    pub added: Option<u64>,
    /// Lines removed, unknown for binary or very large files.
    pub removed: Option<u64>,
}

/// What happened to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind {
    /// New and staged.
    Added,
    /// Contents or permissions changed.
    Modified,
    /// Removed.
    Deleted,
    /// Moved.
    Renamed,
    /// New and never staged.
    Untracked,
    /// Has an unresolved merge conflict.
    Conflicted,
}

impl Repository {
    /// Reads the branch and the uncommitted changes.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read the repository.
    pub async fn status(&self) -> Result<Status> {
        let args = [
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=none",
            "--renames",
        ];
        let output = Run::git(&self.root, args).run().await?;
        let mut status = parse(&output.stdout);
        status.truncated |= output.truncated;

        let base = self.diff_base().await?;
        let args = ["diff", "--numstat", "-z", "--find-renames", &base, "--"];
        let counts = parse_counts(&Run::git(&self.root, args).run().await?.stdout);
        for change in &mut status.changes {
            if let Some(&(added, removed)) = counts.get(&change.path) {
                change.added = added;
                change.removed = removed;
            }
        }

        // Git has no counts for untracked files.
        let root = self.root.clone();
        let changes = std::mem::take(&mut status.changes);
        status.changes = tokio::task::spawn_blocking(move || count_untracked(&root, changes))
            .await
            .map_err(std::io::Error::other)?;
        Ok(status)
    }

    /// What uncommitted changes are compared against.
    pub(crate) async fn diff_base(&self) -> Result<String> {
        if self.has_commits().await? {
            return Ok("HEAD".to_owned());
        }
        // The empty tree, whose name depends on the repository's hash.
        let args = ["hash-object", "-t", "tree", "--stdin"];
        let output = Run::git(&self.root, args).input(Vec::new()).run().await?;
        Ok(output.line())
    }
}

fn parse(bytes: &[u8]) -> Status {
    let mut status = Status {
        branch: None,
        changes: Vec::new(),
        truncated: false,
        has_commits: true,
        upstream: None,
        ahead: 0,
        behind: 0,
    };
    let mut records = bytes.split(|&byte| byte == 0);
    while let Some(record) = records.next() {
        let record = String::from_utf8_lossy(record);
        if let Some(head) = record.strip_prefix("# branch.head ") {
            status.branch = (head != "(detached)").then(|| head.to_owned());
            continue;
        }
        if let Some(oid) = record.strip_prefix("# branch.oid ") {
            status.has_commits = oid != "(initial)";
            continue;
        }
        if let Some(upstream) = record.strip_prefix("# branch.upstream ") {
            status.upstream = Some(upstream.to_owned());
            continue;
        }
        if let Some(counts) = record.strip_prefix("# branch.ab ") {
            // `+ahead -behind`
            let mut numbers = counts
                .split(' ')
                .map(|count| count.trim_start_matches(['+', '-']).parse().unwrap_or(0));
            status.ahead = numbers.next().unwrap_or(0);
            status.behind = numbers.next().unwrap_or(0);
            continue;
        }
        // Fields before the path, which may itself contain spaces.
        let fields = match record.as_bytes().first() {
            Some(b'1') => 9,
            Some(b'2') => 10,
            Some(b'u') => 11,
            Some(b'?') => 2,
            _ => continue,
        };
        let mut parts = record.splitn(fields, ' ');
        let tag = parts.next().unwrap_or_default();
        let codes = if tag == "?" {
            ""
        } else {
            parts.clone().next().unwrap_or_default()
        };
        let Some(path) = parts.last() else {
            continue;
        };
        let old_path = (tag == "2")
            .then(|| records.next())
            .flatten()
            .map(|old| String::from_utf8_lossy(old).into_owned());
        if status.changes.len() == MAX_FILES {
            status.truncated = true;
            break;
        }
        let kind = match tag {
            "?" => ChangeKind::Untracked,
            "u" => ChangeKind::Conflicted,
            "2" => ChangeKind::Renamed,
            _ if codes.contains('D') => ChangeKind::Deleted,
            _ if codes.starts_with('A') => ChangeKind::Added,
            _ => ChangeKind::Modified,
        };
        status.changes.push(FileChange {
            path: path.to_owned(),
            old_path,
            kind,
            added: None,
            removed: None,
        });
    }
    status
}

type Counts = HashMap<String, (Option<u64>, Option<u64>)>;

/// Parses `--numstat -z`: `added\tremoved\tpath`, with the path replaced by
/// two more records (old, new) for renames. Binary files show `-`.
fn parse_counts(bytes: &[u8]) -> Counts {
    let mut counts = Counts::new();
    let mut records = bytes.split(|&byte| byte == 0);
    while let Some(record) = records.next() {
        let record = String::from_utf8_lossy(record);
        let mut parts = record.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let path = if path.is_empty() {
            let _old = records.next();
            match records.next() {
                Some(new) => String::from_utf8_lossy(new).into_owned(),
                None => break,
            }
        } else {
            path.to_owned()
        };
        counts.insert(path, (added.parse().ok(), removed.parse().ok()));
    }
    counts
}

fn count_untracked(root: &Path, mut changes: Vec<FileChange>) -> Vec<FileChange> {
    for change in &mut changes {
        if change.kind == ChangeKind::Untracked
            && let Some(lines) = count_lines(root.join(&change.path))
        {
            change.added = Some(lines);
            change.removed = Some(0);
        }
    }
    changes
}

/// `None` for anything that is not a reasonably small text file.
fn count_lines(path: PathBuf) -> Option<u64> {
    // Not following links, and never opening pipes, which would block.
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_COUNTED_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_COUNTED_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.contains(&0) {
        return None;
    }
    let newlines = bytes.iter().filter(|&&byte| byte == b'\n').count() as u64;
    let unterminated = bytes.last().is_some_and(|&byte| byte != b'\n');
    Some(newlines + u64::from(unterminated))
}
