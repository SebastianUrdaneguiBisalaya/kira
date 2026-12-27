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

        // Before stopping anything, so a refusal does not interrupt the agents.
        self.worktrees_to_remove(&project.path, &sessions, removal)
            .await?;
        for (session, _) in &sessions {
            self.stop_guests(session).await;
            self.stop(session).await?;
        }
        // Again, now that no agent can write.
        let worktrees = self
            .worktrees_to_remove(&project.path, &sessions, removal)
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
            registry.tasks.forget(session);
        }
        Ok(())
    }

    /// Every session of a project and the folder it works in.
    async fn project_sessions(&self, id: &ProjectId) -> Result<Vec<(SessionId, PathBuf)>> {
        let mut filter = SessionFilter {
            project_id: Some(id.clone()),
            ..SessionFilter::default()
        };
        let mut sessions = Vec::new();
        loop {
            let page = self.shared.storage.sessions(filter.clone()).await?;
            let found = page.items.into_iter();
            sessions.extend(found.map(|session| (session.id, session.working_dir)));
            let Some(next) = page.next else {
                return Ok(sessions);
            };
            filter.after = Some(next);
        }
    }

    /// The worktrees of these sessions, once each. With [`Removal::Safe`] it fails if one of
    /// them holds work that would be lost.
    async fn worktrees_to_remove(
        &self,
        project: &Path,
        sessions: &[(SessionId, PathBuf)],
        removal: Removal,
    ) -> Result<Vec<(Repository, PathBuf)>> {
        let mut folders: Vec<&Path> = sessions.iter().map(|(_, dir)| dir.as_path()).collect();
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
