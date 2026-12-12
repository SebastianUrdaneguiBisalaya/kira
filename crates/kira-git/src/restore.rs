//! Restore points: snapshots of a working tree that it can go back to.
//!
//! A snapshot is a commit under `refs/kira/`, built with a private index, so
//! branches, `HEAD` and staged changes are never touched.

use std::{
    ffi::OsStr,
    fs::{self, File},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use crate::{Error, Repository, Result, run::Run};

const REFS: &str = "refs/kira/restore";
/// Hashing a large working tree for the first time is slow.
const TIME_LIMIT: Duration = Duration::from_secs(5 * 60);

/// A restore that has saved the current files but not changed them yet, so
/// the caller can record how to undo it before anything is overwritten.
pub struct PendingRestore {
    repository: Repository,
    index: Index,
    target: String,
    saved: String,
}

impl PendingRestore {
    /// Snapshot of the files as they are now.
    pub fn saved(&self) -> &str {
        &self.saved
    }

    /// Brings the files to the target snapshot: changed and deleted files come
    /// back, and files created since are removed. Ignored files are kept.
    ///
    /// # Errors
    ///
    /// Fails if git cannot write the files.
    pub async fn apply(self) -> Result<()> {
        let args = ["read-tree", "--reset", "-u", self.target.as_str()];
        self.index.git(&self.repository.root, args).run().await?;
        Ok(())
    }
}

impl Repository {
    /// Saves every file that is not ignored, and returns the snapshot's id.
    /// `group` names who it belongs to.
    ///
    /// # Errors
    ///
    /// Fails if `group` is not usable in a ref name or git cannot read a file.
    pub async fn save_restore_point(&self, group: &str) -> Result<String> {
        check_group(group)?;
        let index = self.snapshot_index().await?;
        self.commit_index(&index, group).await
    }

    /// The tree of the files as they are now, to compare with a snapshot's
    /// without saving anything.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read a file.
    pub async fn files_tree(&self) -> Result<String> {
        let index = self.snapshot_index().await?;
        Ok(index.git(&self.root, ["write-tree"]).run().await?.line())
    }

    /// The tree a saved snapshot holds.
    ///
    /// # Errors
    ///
    /// Fails if `commit` is not a saved snapshot.
    pub async fn snapshot_tree(&self, commit: &str) -> Result<String> {
        check_commit(commit)?;
        let spec = format!("{commit}^{{tree}}");
        Ok(Run::git(&self.root, ["rev-parse", spec.as_str()])
            .run()
            .await?
            .line())
    }

    /// Saves the current files in `group`, ready to restore `target`.
    ///
    /// # Errors
    ///
    /// Fails if `target` is not a saved snapshot or the current files cannot
    /// be saved.
    pub async fn prepare_restore(&self, group: &str, target: &str) -> Result<PendingRestore> {
        check_group(group)?;
        check_commit(target)?;
        let index = self.snapshot_index().await?;
        let tree = index.git(&self.root, ["write-tree"]).run().await?.line();
        let args = [
            "diff-tree",
            "-r",
            "-z",
            "--name-only",
            "--no-renames",
            "--diff-filter=A",
            tree.as_str(),
            target,
        ];
        let missing = Run::git(&self.root, args).run().await?;
        if missing.truncated {
            return Err(Error::Failed("too many files to restore".into()));
        }
        // Ignored files are not in the snapshot. The ones the restore would
        // overwrite are added to it, so that they can be brought back.
        let mut in_the_way = Vec::new();
        for path in missing.stdout.split(|&byte| byte == 0) {
            if path.is_empty() {
                continue;
            }
            let path = std::str::from_utf8(path)
                .map_err(|_| Error::InvalidPath(String::from_utf8_lossy(path).into_owned()))?;
            if let Some(found) = obstacle(&self.root, path) {
                in_the_way.extend_from_slice(found.as_bytes());
                in_the_way.push(0);
            }
        }
        if !in_the_way.is_empty() {
            let args = [
                "add",
                "--force",
                "--pathspec-from-file=-",
                "--pathspec-file-nul",
            ];
            index.git(&self.root, args).input(in_the_way).run().await?;
        }
        let saved = self.commit_index(&index, group).await?;
        Ok(PendingRestore {
            repository: self.clone(),
            index,
            target: target.to_owned(),
            saved,
        })
    }

    /// Forgets a snapshot, letting git reclaim its space.
    ///
    /// # Errors
    ///
    /// Fails if git cannot delete the ref.
    pub async fn delete_restore_point(&self, group: &str, commit: &str) -> Result<()> {
        check_group(group)?;
        check_commit(commit)?;
        let name = format!("{REFS}/{group}/{commit}");
        Run::git(&self.root, ["update-ref", "-d", name.as_str()])
            .run()
            .await?;
        Ok(())
    }

    /// A private copy of the index with the working tree added to it.
    async fn snapshot_index(&self) -> Result<Index> {
        let args = ["rev-parse", "--absolute-git-dir"];
        let git_dir = PathBuf::from(Run::git(&self.root, args).run().await?.line());
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let index = Index(git_dir.join(format!("kira-index-{}-{number}", std::process::id())));
        copy_index(&git_dir.join("index"), &index.0).await?;
        index.git(&self.root, ["add", "--all"]).run().await?;
        Ok(index)
    }

    async fn commit_index(&self, index: &Index, group: &str) -> Result<String> {
        let tree = index.git(&self.root, ["write-tree"]).run().await?.line();
        let args = ["commit-tree", tree.as_str(), "-m", "Kira restore point"];
        // Works even if the user has not configured who they are.
        let commit = Run::git(&self.root, args)
            .env("GIT_AUTHOR_NAME", "Kira")
            .env("GIT_AUTHOR_EMAIL", "kira@localhost")
            .env("GIT_COMMITTER_NAME", "Kira")
            .env("GIT_COMMITTER_EMAIL", "kira@localhost")
            .run()
            .await?
            .line();
        let name = format!("{REFS}/{group}/{commit}");
        Run::git(&self.root, ["update-ref", name.as_str(), commit.as_str()])
            .run()
            .await?;
        Ok(commit)
    }
}

/// A temporary index file, deleted on drop.
struct Index(PathBuf);

impl Index {
    /// A git command that uses this index instead of the user's.
    fn git<I, S>(&self, dir: &Path, args: I) -> Run
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Run::git(dir, args)
            .env("GIT_INDEX_FILE", &self.0)
            .time_limit(TIME_LIMIT)
    }
}

impl Drop for Index {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        // Left behind if git was killed.
        let _ = fs::remove_file(self.0.with_added_extension("lock"));
    }
}

/// Starting from the user's index saves hashing unchanged files again.
async fn copy_index(from: &Path, to: &Path) -> Result<()> {
    let (from, to) = (from.to_path_buf(), to.to_path_buf());
    tokio::task::spawn_blocking(move || {
        let modified = match fs::metadata(&from) {
            Ok(metadata) => metadata.modified()?,
            // Nothing was ever staged.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        fs::copy(&from, &to)?;
        // Git compares file times with the index's to spot edits made right
        // after it was written; a newer time would hide them.
        File::options()
            .write(true)
            .open(&to)?
            .set_modified(modified)
    })
    .await
    .map_err(std::io::Error::other)??;
    Ok(())
}

/// What on disk would be overwritten by creating the file `path`: a file where
/// one of its folders goes, or whatever is at the path itself.
fn obstacle<'a>(root: &Path, path: &'a str) -> Option<&'a str> {
    let ends = path.match_indices('/').map(|(at, _)| at);
    for end in ends.chain([path.len()]) {
        let prefix = &path[..end];
        let metadata = fs::symlink_metadata(root.join(prefix)).ok()?;
        if !metadata.is_dir() || end == path.len() {
            return Some(prefix);
        }
    }
    None
}

fn check_group(group: &str) -> Result<()> {
    let safe = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if group.is_empty() || !group.chars().all(safe) {
        return Err(Error::InvalidName(group.to_owned()));
    }
    Ok(())
}

fn check_commit(commit: &str) -> Result<()> {
    if commit.len() < 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::InvalidCommit(commit.to_owned()));
    }
    Ok(())
}
