//! Removing a project with everything Kira created for it.

use std::path::{Path, PathBuf};

use kira_core::SessionId;
use kira_git::{Removal, Repository};
use kira_storage::{ProjectId, SessionFilter};

use crate::{Error, Result, SessionManager, own_worktree};

impl SessionManager {
    /// Stops a project's sessions and forgets the project and its history. The worktrees of its
    /// sessions and their snapshots go with it; the project folder, the branches and their
    /// commits stay.
    ///
    /// Every worktree is checked before the first one is removed, so a refusal loses nothing.
    /// If the project folder is gone, such as one on an unplugged drive, its worktrees are left
    /// where they are: without the repository nobody can tell what they hold.
    ///
    /// # Errors
    ///
    /// Fails if there is no such project or something cannot be stopped or deleted. With
    /// [`Removal::Safe`], [`kira_git::Error::UncommittedChanges`] or
    /// [`kira_git::Error::UnreferencedCommits`] if a worktree holds work that would be lost.
    /// Pass [`Removal::DiscardChanges`] only after the user confirmed it.
    pub async fn remove_project(&self, id: &ProjectId, removal: Removal) -> Result<()> {
        let projects = self.shared.storage.projects().await?;
        let project = projects
            .into_iter()
            .find(|project| &project.id == id)
            .ok_or(Error::Storage(kira_storage::Error::NotFound))?;
        let sessions = self.project_sessions(id).await?;

        let folders = |sessions: &[(SessionId, Vec<PathBuf>)]| -> Vec<PathBuf> {
            let folders = sessions.iter().flat_map(|(_, folders)| folders);
            folders.cloned().collect()
        };

        // Before stopping anything, so a refusal does not interrupt the agents.
        self.worktrees_to_remove(&project.path, &folders(&sessions), removal)
            .await?;
        for (session, _) in &sessions {
            self.stop_guest(session).await;
            self.stop(session).await?;
        }
        // Again, now that no agent can write nor get another worktree.
        let sessions = self.project_sessions(id).await?;
        let worktrees = self
            .worktrees_to_remove(&project.path, &folders(&sessions), removal)
            .await?;
        for (repository, path) in &worktrees {
            repository.remove_worktree(path, removal).await?;
        }

        // Worktrees share the snapshots of the project's repository.
        let repository = Repository::open(&project.path).await.ok();
        for (session, _) in &sessions {
            self.delete_restore_points(session, repository.clone())
                .await?;
        }
        self.shared.storage.remove_project(id.clone()).await?;
        let mut registry = self.shared.registry();
        for (session, _) in &sessions {
            registry.slots.remove(session);
        }
        Ok(())
    }

    /// Removes every project as [`Self::remove_project`] does, the statistics and the limits the
    /// providers reported. Only the settings are kept.
    ///
    /// Every worktree of every project is checked first, so a refusal loses nothing.
    ///
    /// # Errors
    ///
    /// Those of [`Self::remove_project`]. If one cannot be removed halfway, the ones before it are
    /// already gone.
    pub async fn delete_all_data(&self, removal: Removal) -> Result<()> {
        let storage = &self.shared.storage;
        let projects = storage.projects().await?;
        for project in &projects {
            let sessions = self.project_sessions(&project.id).await?;
            let folders: Vec<_> = sessions
                .into_iter()
                .flat_map(|(_, folders)| folders)
                .collect();
            self.worktrees_to_remove(&project.path, &folders, removal)
                .await?;
        }
        for project in &projects {
            self.remove_project(&project.id, removal).await?;
        }
        // Last: the turns that were stopped are recorded too.
        storage.delete_statistics().await?;
        storage.delete_usage_limits().await?;
        Ok(())
    }

    /// Every session of a project and the folders it and its tasks work in.
    async fn project_sessions(&self, id: &ProjectId) -> Result<Vec<(SessionId, Vec<PathBuf>)>> {
        let storage = &self.shared.storage;
        let mut filter = SessionFilter {
            project_id: Some(id.clone()),
            ..SessionFilter::default()
        };
        let mut sessions = Vec::new();
        loop {
            let page = storage.sessions(filter.clone()).await?;
            for session in page.items {
                let mut folders = storage.task_worktrees(session.id.clone()).await?;
                folders.push(session.working_dir);
                sessions.push((session.id, folders));
            }
            let Some(next) = page.next else {
                return Ok(sessions);
            };
            filter.after = Some(next);
        }
    }

    /// The worktrees of the project among these folders, once each. With [`Removal::Safe`] it fails if one of
    /// them holds work that would be lost.
    pub(crate) async fn worktrees_to_remove(
        &self,
        project: &Path,
        folders: &[PathBuf],
        removal: Removal,
    ) -> Result<Vec<(Repository, PathBuf)>> {
        let mut folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
        folders.sort_unstable();
        folders.dedup();
        let mut worktrees = Vec::new();
        for folder in folders {
            let Some((repository, path)) = own_worktree(project, folder).await? else {
                continue;
            };
            if removal == Removal::Safe {
                repository.check_worktree_removal(&path).await?;
            }
            worktrees.push((repository, path));
        }
        Ok(worktrees)
    }
}
