//! Keeps the branch of each session up to date: agents, terminals and the user can switch it,
//! and sessions in the same folder share it.

use std::path::Path;

use kira_git::Repository;

use crate::{Change, Result, SessionManager, Shared};

impl SessionManager {
    /// Records that `dir` is on `branch`, for a caller that has just read it.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be saved.
    pub async fn record_branch(&self, dir: &Path, branch: Option<String>) -> Result<()> {
        record(&self.shared, dir, branch).await
    }

    /// Reads the branch of `dir` again, such as after a command in a terminal there. A folder
    /// that is gone or has no git keeps what it had.
    ///
    /// # Errors
    ///
    /// Fails if it cannot be saved.
    pub async fn refresh_branch(&self, dir: &Path) -> Result<()> {
        refresh(&self.shared, dir).await
    }

    /// Reads the branch of every folder with sessions again, for changes made while nobody was
    /// looking. A folder that is gone or has no git keeps what it had.
    ///
    /// # Errors
    ///
    /// Fails if the sessions cannot be read or saved.
    pub async fn refresh_branches(&self) -> Result<()> {
        for dir in self.shared.storage.working_dirs().await? {
            refresh(&self.shared, &dir).await?;
        }
        Ok(())
    }
}

/// Reads the branch of `dir` and records it.
pub(crate) async fn refresh(shared: &Shared, dir: &Path) -> Result<()> {
    let Ok(repository) = Repository::open(dir).await else {
        return Ok(());
    };
    let Ok(branch) = repository.checked_out_branch().await else {
        return Ok(());
    };
    record(shared, dir, branch).await
}

async fn record(shared: &Shared, dir: &Path, branch: Option<String>) -> Result<()> {
    // Announced once however many share the folder: lists read all of them again.
    if let Some(id) = shared.storage.set_branch(dir, branch).await? {
        shared.publish(&id, Change::Branch);
    }
    Ok(())
}
