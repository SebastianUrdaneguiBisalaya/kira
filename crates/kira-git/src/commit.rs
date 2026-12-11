//! Creating commits.

use std::{collections::HashSet, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{Error, Repository, Result, check_path, run::Run};

/// Hooks may run a whole test suite.
const COMMIT_TIME_LIMIT: Duration = Duration::from_secs(10 * 60);

/// What goes into a commit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Selection {
    /// Every change, including new files.
    All,
    /// Only these files. A rename needs both its paths.
    Files(Vec<String>),
}

impl Repository {
    /// Commits the selected changes and returns the new commit's id. The
    /// user's hooks run as usual.
    ///
    /// # Errors
    ///
    /// Fails if there is nothing to commit, a path leaves the repository, or
    /// git or a hook rejects the commit.
    pub async fn commit(&self, message: &str, selection: &Selection) -> Result<String> {
        let mut add = vec!["add", "--all"];
        let mut commit = vec!["commit", "--cleanup=strip", "--file=-"];
        let paths = match selection {
            Selection::All => None,
            Selection::Files(files) => {
                // Without paths git would commit whatever happens to be staged.
                if files.is_empty() {
                    return Err(Error::NothingToCommit);
                }
                for file in files {
                    check_path(file)?;
                }
                Some(files)
            }
        };

        match paths {
            None => {
                Run::git(&self.root, add).run().await?;
            }
            Some(files) => {
                let stageable = self.stageable(files).await?;
                if !stageable.is_empty() {
                    add.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
                    Run::git(&self.root, add)
                        .input(nul_separated(&stageable))
                        .run()
                        .await?;
                }
            }
        }

        // The message goes through stdin, so the paths cannot.
        commit.push("--");
        commit.extend(paths.into_iter().flatten().map(String::as_str));
        Run::git(&self.root, commit)
            .input(message.as_bytes().to_vec())
            .time_limit(COMMIT_TIME_LIMIT)
            .run()
            .await?;

        let head = Run::git(&self.root, ["rev-parse", "HEAD"]).run().await?;
        Ok(head.line())
    }

    /// The files `git add` accepts: it rejects a deletion already staged.
    async fn stageable<'a>(&self, files: &'a [String]) -> Result<Vec<&'a str>> {
        let output = Run::git(&self.root, ["ls-files", "--deleted", "-z"])
            .run()
            .await?;
        let deleted: HashSet<_> = output.stdout.split(|&byte| byte == 0).collect();
        Ok(files
            .iter()
            .filter(|file| {
                self.root.join(file).symlink_metadata().is_ok() || deleted.contains(file.as_bytes())
            })
            .map(String::as_str)
            .collect())
    }
}

fn nul_separated(paths: &[&str]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for path in paths {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(0);
    }
    bytes
}
