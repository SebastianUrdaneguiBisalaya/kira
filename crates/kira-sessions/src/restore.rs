//! Undo: the files of a session are saved before every message, and can be
//! brought back.

use std::{path::Path, sync::Arc};

use kira_core::SessionId;
use kira_git::Repository;
use kira_storage::{RestorePoint, SessionRecord};

use crate::{Error, Result, SessionManager, slot::Slot};

impl SessionManager {
    /// Where a session can go back to, newest first. `None` if its folder is
    /// not under git, so there is no undo. Points whose files are the same as
    /// now are left out: restoring them would change nothing.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist or git cannot be run.
    pub async fn restore_points(&self, id: &SessionId) -> Result<Option<Vec<RestorePoint>>> {
        let record = self.shared.storage.session(id.clone()).await?;
        let Some(repository) = repository(&record.working_dir).await? else {
            return Ok(None);
        };
        let mut points = self.shared.storage.restore_points(id.clone()).await?;
        let now = repository.files_tree().await?;
        let mut differing = Vec::with_capacity(points.len());
        for point in points.drain(..) {
            // A snapshot git cannot read is kept: hiding it would hide the undo.
            let same = repository
                .snapshot_tree(&point.commit)
                .await
                .is_ok_and(|tree| tree == now);
            if !same {
                differing.push(point);
            }
        }
        Ok(Some(differing))
    }

    /// Brings the session's files back to a restore point. The current files
    /// are saved first as a new point, so this can be undone. Call it only
    /// after the user confirmed.
    ///
    /// # Errors
    ///
    /// [`Error::Busy`] while any session is working in the same folder. Fails
    /// if the point does not exist or the files cannot be saved or written.
    pub async fn restore(&self, id: &SessionId, point: i64) -> Result<()> {
        let record = self.shared.storage.session(id.clone()).await?;
        let folder = self.folder(&record.working_dir);
        // No message can be sent to this folder until it is done.
        let _folder = folder.lock().await;
        let busy = self
            .shared
            .registry()
            .slots
            .values()
            .any(|slot| slot.working_dir == record.working_dir && slot.is_active());
        if busy {
            return Err(Error::Busy);
        }
        let target = self.shared.storage.restore_point(id.clone(), point).await?;
        let repository = Repository::open(&record.working_dir).await?;
        let pending = repository
            .prepare_restore(id.as_str(), &target.commit)
            .await?;
        // Recorded before any file changes, in case it fails halfway.
        let unused = self
            .shared
            .storage
            .add_restore_point(id.clone(), None, pending.saved().to_owned())
            .await?;
        pending.apply().await?;
        forget(&repository, id, &unused).await;
        Ok(())
    }

    /// The lock of a working folder, shared by the sessions in it.
    pub(crate) fn folder(&self, path: &Path) -> Arc<tokio::sync::Mutex<()>> {
        let mut registry = self.shared.registry();
        Arc::clone(registry.folders.entry(path.to_path_buf()).or_default())
    }

    /// Saves the files before a message is sent. `None` without git.
    pub(crate) async fn save_files(
        &self,
        record: &SessionRecord,
    ) -> Result<Option<(Repository, String)>> {
        let Some(repository) = repository(&record.working_dir).await? else {
            return Ok(None);
        };
        let commit = repository.save_restore_point(record.id.as_str()).await?;
        Ok(Some((repository, commit)))
    }

    /// Records a saved snapshot as the one taken before `message`.
    pub(crate) async fn record_restore_point(
        &self,
        id: &SessionId,
        message: i64,
        (repository, commit): (Repository, String),
    ) -> Result<()> {
        let unused = self
            .shared
            .storage
            .add_restore_point(id.clone(), Some(message), commit)
            .await?;
        forget(&repository, id, &unused).await;
        Ok(())
    }

    /// Deletes messages the agent never read, and the snapshots saved before
    /// them.
    pub(crate) async fn withdraw(&self, slot: &Slot, messages: Vec<i64>) -> Result<()> {
        let unused = self
            .shared
            .storage
            .delete_messages(slot.id.clone(), messages)
            .await?;
        if unused.is_empty() {
            return Ok(());
        }
        if let Some(repository) = repository(&slot.working_dir).await? {
            forget(&repository, &slot.id, &unused).await;
        }
        Ok(())
    }

    /// Deletes a session's snapshots from git. `known` is where they
    /// live when the session's folder was removed; otherwise its own folder is used.
    pub(crate) async fn delete_restore_points(
        &self,
        id: &SessionId,
        known: Option<Repository>,
    ) -> Result<()> {
        let record = self.shared.storage.session(id.clone()).await?;
        // The folder may be gone; that must not keep the session from being
        // deleted.
        let repository = match known {
            Some(repository) => Some(repository),
            None => repository(&record.working_dir).await.ok().flatten(),
        };
        if let Some(repository) = repository {
            let points = self.shared.storage.restore_points(id.clone()).await?;
            let commits: Vec<_> = points.into_iter().map(|point| point.commit).collect();
            forget(&repository, id, &commits).await;
        }
        Ok(())
    }
}

async fn repository(dir: &Path) -> Result<Option<Repository>> {
    match Repository::open(dir).await {
        Ok(repository) => Ok(Some(repository)),
        Err(kira_git::Error::NotARepository(_) | kira_git::Error::NotInstalled(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

async fn forget(repository: &Repository, id: &SessionId, commits: &[String]) {
    for commit in commits {
        // A snapshot left behind only takes space.
        let _ = repository.delete_restore_point(id.as_str(), commit).await;
    }
}
