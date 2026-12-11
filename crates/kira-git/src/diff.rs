//! The changes inside one file.

use serde::{Deserialize, Serialize};

use crate::{ChangeKind, FileChange, Repository, Result, check_path, run::Run};

/// Longer diffs are cut off.
const MAX_BYTES: usize = 512 * 1024;

/// A file's changes as a unified diff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Diff {
    /// The patch text.
    pub text: String,
    /// The end was left out because it was too long.
    pub truncated: bool,
}

impl Repository {
    /// The uncommitted changes of a file listed by [`status`](Self::status).
    ///
    /// # Errors
    ///
    /// Fails if the path leaves the repository or git cannot compare it.
    pub async fn diff(&self, change: &FileChange) -> Result<Diff> {
        check_path(&change.path)?;
        // External tools would replace the patch format.
        let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-textconv"];
        let untracked = change.kind == ChangeKind::Untracked;
        let base;
        if untracked {
            args.extend(["--no-index", "--", "/dev/null", &change.path]);
        } else {
            base = self.diff_base().await?;
            args.extend(["--find-renames", &base, "--"]);
            if let Some(old) = &change.old_path {
                check_path(old)?;
                args.push(old);
            }
            args.push(&change.path);
        }
        let output = Run::git(&self.root, args).limit(MAX_BYTES).output().await?;
        // Comparing without an index exits with 1 when there are differences.
        if !(output.success || untracked && output.code == Some(1)) {
            return Err(output.error());
        }
        Ok(Diff {
            text: String::from_utf8_lossy(&output.stdout).into_owned(),
            truncated: output.truncated,
        })
    }
}
