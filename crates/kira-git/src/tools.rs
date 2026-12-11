//! Whether the user's `git` and `gh` are there, for onboarding.
//!
//! Only looked at: Kira never installs them or signs anyone in.

use std::{env, path::Path, time::Duration};

use serde::Serialize;
use ts_rs::TS;

use crate::{Error, github, run::Run};

/// Version and sign-in checks answer at once; a hung one must not hold
/// onboarding.
const TIME_LIMIT: Duration = Duration::from_secs(15);

/// The state of the GitHub CLI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GhState {
    /// There is no `gh` to run.
    Missing,
    /// Installed, with no account to use.
    SignedOut,
    /// Installed and signed in.
    SignedIn,
}

/// The tools Kira's git and GitHub features run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Tools {
    /// `git` can be run.
    pub git: bool,
    /// The GitHub CLI.
    pub gh: GhState,
}

/// Looks for `git` and `gh`, and whether `gh` is signed in.
pub async fn tools() -> Tools {
    tools_with(&github::locate()).await
}

async fn tools_with(gh: &Path) -> Tools {
    // Any folder: none of these commands reads a repository.
    let dir = env::temp_dir();
    let (git, gh) = tokio::join!(git_runs(&dir), gh_state(gh, &dir));
    Tools { git, gh }
}

async fn git_runs(dir: &Path) -> bool {
    Run::git(dir, ["--version"])
        .time_limit(TIME_LIMIT)
        .output()
        .await
        .is_ok_and(|output| output.success)
}

async fn gh_state(program: &Path, dir: &Path) -> GhState {
    let found = Run::gh(program, dir, ["auth", "status", "--active"])
        .time_limit(TIME_LIMIT)
        .output()
        .await;
    match found {
        Ok(output) if output.success => GhState::SignedIn,
        Err(Error::NotInstalled(_)) => GhState::Missing,
        _ => GhState::SignedOut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_missing_gh_is_reported_as_missing() {
        let dir = env::temp_dir();
        let missing = dir.join(format!("kira-no-gh-{}", std::process::id()));
        assert_eq!(gh_state(&missing, &dir).await, GhState::Missing);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn tells_signed_in_from_signed_out() {
        use std::{fs, os::unix::fs::PermissionsExt};

        let root = env::temp_dir().join(format!("kira-gh-{}", std::process::id()));
        fs::create_dir_all(&root).expect("folder");
        let mut found = Vec::new();
        for (name, exit) in [("in", 0), ("out", 1)] {
            let program = root.join(name);
            fs::write(&program, format!("#!/bin/sh\nexit {exit}\n")).expect("script");
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
            found.push(gh_state(&program, &root).await);
        }
        fs::remove_dir_all(&root).expect("cleans up");

        assert_eq!(found, [GhState::SignedIn, GhState::SignedOut]);
    }
}
