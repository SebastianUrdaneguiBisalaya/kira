//! Runs several agent sessions at once, independently of each other, and
//! records what happens in them.
//!
//! Agents orchestrate their own subagents; this crate only keeps track of them.

#![warn(missing_docs)]

mod error;
mod slot;
mod update;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use kira_core::{
    AgentDriver, Message, ProviderId, Role, SessionConfig, SessionHandle, SessionId, SessionState,
};
use kira_storage::{NewSession, ProjectId, SessionRecord, Storage};
use tokio::{sync::broadcast, task::JoinSet};

pub use error::{Error, Result};
pub use update::{Change, RunningSubagent, SessionUpdate, Workspace};

use crate::slot::{Connection, Slot};

/// Updates a slow subscriber can fall behind by before it starts missing them.
const UPDATE_BUFFER: usize = 1024;

/// Owns every running session. Cloning it is cheap and shares the sessions.
#[derive(Clone)]
pub struct SessionManager {
    shared: Arc<Shared>,
}

struct Shared {
    storage: Storage,
    drivers: HashMap<ProviderId, Arc<dyn AgentDriver>>,
    registry: Mutex<Registry>,
    updates: broadcast::Sender<SessionUpdate>,
}

/// Sessions used since the app started.
#[derive(Default)]
struct Registry {
    slots: HashMap<SessionId, Arc<Slot>>,
    shutting_down: bool,
}

impl Shared {
    fn registry(&self) -> MutexGuard<'_, Registry> {
        self.registry.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn publish(&self, session_id: &SessionId, change: Change) {
        // Fails only when nobody is subscribed.
        let _ = self.updates.send(SessionUpdate {
            session_id: session_id.clone(),
            change,
        });
    }

    /// Records a new state and announces it.
    async fn set_state(&self, slot: &Slot, state: SessionState) -> Result<()> {
        slot.activity().state = state;
        self.storage
            .set_session_state(slot.id.clone(), state)
            .await?;
        self.publish(&slot.id, Change::State { state });
        Ok(())
    }
}

impl SessionManager {
    /// A manager that can run sessions of the given providers.
    pub fn new(storage: Storage, drivers: Vec<Arc<dyn AgentDriver>>) -> Self {
        let (updates, _) = broadcast::channel(UPDATE_BUFFER);
        Self {
            shared: Arc::new(Shared {
                storage,
                drivers: drivers.into_iter().map(|d| (d.id(), d)).collect(),
                registry: Mutex::default(),
                updates,
            }),
        }
    }

    /// Changes in all sessions, from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<SessionUpdate> {
        self.shared.updates.subscribe()
    }

    /// Creates a session. Its agent starts with the first message.
    ///
    /// # Errors
    ///
    /// Fails if the provider is unknown or the session cannot be saved.
    pub async fn create(&self, new: NewSession) -> Result<SessionRecord> {
        self.driver(&new.provider)?;
        Ok(self.shared.storage.create_session(new).await?)
    }

    /// Sends a message, starting or resuming the agent if it is not running.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist, the agent cannot be started or
    /// reached, or the app is quitting.
    pub async fn send(&self, id: &SessionId, text: String) -> Result<()> {
        let record = self.shared.storage.session(id.clone()).await?;
        let slot = self.slot(&record)?;
        let handle = self.connect(&slot, &record).await?;

        self.shared
            .storage
            .append_message(
                id.clone(),
                Message {
                    role: Role::User,
                    text: text.clone(),
                },
            )
            .await?;
        // Before sending, so that a fast reply cannot be overwritten by it.
        self.shared.set_state(&slot, SessionState::Working).await?;
        if let Err(error) = handle.send(&text).await {
            self.shared.set_state(&slot, SessionState::Done).await?;
            return Err(error.into());
        }
        Ok(())
    }

    /// Stops a session's agent. The conversation is kept and the next message
    /// resumes it. Stopping an idle session does nothing.
    ///
    /// # Errors
    ///
    /// Fails if the agent cannot be terminated or the state cannot be saved.
    pub async fn stop(&self, id: &SessionId) -> Result<()> {
        let slot = self.shared.registry().slots.get(id).cloned();
        match slot {
            Some(slot) => stop_slot(&self.shared, &slot).await,
            None => Ok(()),
        }
    }

    /// Stops a session and deletes its history.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist or cannot be stopped or deleted.
    pub async fn delete(&self, id: &SessionId) -> Result<()> {
        self.stop(id).await?;
        self.shared.storage.delete_session(id.clone()).await?;
        self.shared.registry().slots.remove(id);
        Ok(())
    }

    /// Subagents currently running in a session, oldest first.
    pub fn subagents(&self, id: &SessionId) -> Vec<RunningSubagent> {
        let slot = self.shared.registry().slots.get(id).cloned();
        slot.map(|slot| slot.running_subagents())
            .unwrap_or_default()
    }

    /// How many sessions are in the middle of something. Quitting should ask
    /// for confirmation when this is not zero.
    pub fn active_sessions(&self) -> usize {
        self.shared
            .registry()
            .slots
            .values()
            .filter(|slot| slot.is_active())
            .count()
    }

    /// Where a new session of this project should work by default: a worktree
    /// if another session is active there, so they do not edit the same files.
    pub fn suggested_workspace(&self, project_id: &ProjectId) -> Workspace {
        let busy = self
            .shared
            .registry()
            .slots
            .values()
            .any(|slot| &slot.project_id == project_id && slot.is_active());
        if busy {
            Workspace::NewWorktree
        } else {
            Workspace::ProjectFolder
        }
    }

    /// Terminates every agent, for when the app quits. No session can be
    /// started afterwards.
    ///
    /// # Errors
    ///
    /// Returns the first failure, after trying to stop all of them.
    pub async fn shutdown(&self) -> Result<()> {
        let slots: Vec<_> = {
            let mut registry = self.shared.registry();
            registry.shutting_down = true;
            registry.slots.values().cloned().collect()
        };
        // Together, so quitting takes as long as the slowest one.
        let mut stopping = JoinSet::new();
        for slot in slots {
            let shared = Arc::clone(&self.shared);
            stopping.spawn(async move { stop_slot(&shared, &slot).await });
        }
        let mut outcome = Ok(());
        while let Some(joined) = stopping.join_next().await {
            let stopped = joined.unwrap_or(Err(Error::Interrupted));
            outcome = outcome.and(stopped);
        }
        outcome
    }

    fn driver(&self, id: &ProviderId) -> Result<&Arc<dyn AgentDriver>> {
        self.shared
            .drivers
            .get(id)
            .ok_or_else(|| Error::UnknownProvider(id.clone()))
    }

    fn slot(&self, record: &SessionRecord) -> Result<Arc<Slot>> {
        let mut registry = self.shared.registry();
        if registry.shutting_down {
            return Err(Error::ShuttingDown);
        }
        let slot = registry
            .slots
            .entry(record.id.clone())
            .or_insert_with(|| Arc::new(Slot::new(record)));
        Ok(Arc::clone(slot))
    }

    /// The running agent of a session, starting it if needed. Only this
    /// session waits while it starts.
    async fn connect(
        &self,
        slot: &Arc<Slot>,
        record: &SessionRecord,
    ) -> Result<Arc<dyn SessionHandle>> {
        let mut connection = slot.connection.lock().await;
        // Checked under the lock `shutdown` takes to stop this session.
        if self.shared.registry().shutting_down {
            return Err(Error::ShuttingDown);
        }
        if let Some(open) = connection.as_ref() {
            return Ok(Arc::clone(&open.handle));
        }
        let driver = self.driver(&record.provider)?;
        let config = SessionConfig {
            working_dir: record.working_dir.clone(),
            model: record.model.clone(),
            permission_mode: record.permission_mode,
        };
        let session = match &record.resume_token {
            Some(token) => driver.resume(token.clone(), config).await?,
            None => driver.start(config).await?,
        };
        let handle: Arc<dyn SessionHandle> = Arc::from(session.handle);
        let generation = slot.next_generation();
        *connection = Some(Connection {
            handle: Arc::clone(&handle),
            generation,
        });
        // Holds no handle, so dropping the connection ends the agent, which
        // closes the events and ends this task.
        tokio::spawn(slot::listen(
            Arc::clone(&self.shared),
            Arc::clone(slot),
            generation,
            session.events,
        ));
        Ok(handle)
    }
}

async fn stop_slot(shared: &Shared, slot: &Slot) -> Result<()> {
    let Some(open) = slot.connection.lock().await.take() else {
        return Ok(());
    };
    // Makes the listener of this connection stop changing the session.
    slot.next_generation();
    let stopped = open.handle.stop().await;
    slot.activity().subagents.clear();
    shared.set_state(slot, SessionState::Done).await?;
    Ok(stopped?)
}
