//! Files that two worktrees of a repository changed apart, which may conflict when they meet.

use std::{collections::HashSet, fs, path::Path};

use crate::{Repository, Result, run::Run};

/// Most files reported.
const MAX_FILES: usize = 200;
/// Larger files are taken as different without reading them.
const MAX_COMPARED_BYTES: u64 = 4 * 1024 * 1024;

impl Repository {
    /// Files changed here and in `other`, another worktree of the same repository, since their
    /// commits parted, committed or not. The ones that ended up the same are left out. Only
    /// reads, and reports a bounded number of them, in order.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read either worktree, such as one without commits.
    pub async fn overlap(&self, other: &Repository) -> Result<Vec<String>> {
        let args = ["rev-parse", "HEAD"];
        let theirs = Run::git(&other.root, args).run().await?.line();
        let args = ["merge-base", "HEAD", &theirs];
        let output = Run::git(&self.root, args).output().await?;
        match output.code {
            Some(0) => {}
            // They have no history in common.
            Some(1) => return Ok(Vec::new()),
            _ => return Err(output.error()),
        }
        let base = output.line();
        let mine = self.changed_since(&base).await?;
        if mine.is_empty() {
            return Ok(Vec::new());
        }
        let theirs = other.changed_since(&base).await?;
        let mut both: Vec<String> = mine.intersection(&theirs).cloned().collect();
        both.sort_unstable();

        let (here, there) = (self.root.clone(), other.root.clone());
        let differing = tokio::task::spawn_blocking(move || {
            both.into_iter()
                .filter(|path| !same_contents(&here.join(path), &there.join(path)))
                .take(MAX_FILES)
                .collect()
        });
        Ok(differing.await.map_err(std::io::Error::other)?)
    }

    /// Paths that differ from `commit` in this worktree, new files included.
    async fn changed_since(&self, commit: &str) -> Result<HashSet<String>> {
        let args = ["diff", "--name-only", "-z", "--no-renames", commit, "--"];
        let tracked = Run::git(&self.root, args).run().await?;
        let args = ["ls-files", "--others", "--exclude-standard", "-z"];
        let untracked = Run::git(&self.root, args).run().await?;
        let mut paths = HashSet::new();
        for output in [tracked, untracked] {
            let mut names: Vec<_> = output.stdout.split(|&byte| byte == 0).collect();
            // Empty, or cut in the middle.
            names.pop();
            paths.extend(
                names
                    .into_iter()
                    .map(|name| String::from_utf8_lossy(name).into_owned()),
            );
        }
        Ok(paths)
    }
}

/// Whether both files hold the same, or neither exists.
fn same_contents(one: &Path, other: &Path) -> bool {
    match (fs::symlink_metadata(one), fs::symlink_metadata(other)) {
        (Ok(a), Ok(b)) => {
            a.is_file()
                && b.is_file()
                && a.len() == b.len()
                && a.len() <= MAX_COMPARED_BYTES
                && matches!((fs::read(one), fs::read(other)), (Ok(a), Ok(b)) if a == b)
        }
        (Err(_), Err(_)) => true,
        _ => false,
    }
}
