//! Runs several agent sessions at once, independently of each other, and
//! records what happens in them.
//!
//! Agents orchestrate their own subagents, which this crate only keeps track of. It also runs the
//! agents that a session's agent gives tasks to.

#![warn(missing_docs)]

mod branch;
mod child;
mod error;
mod guest;
mod leftover;
mod limits;
mod mentions;
mod overlap;
mod project;
mod restore;
mod review;
mod slot;
mod tasks;
mod title;
mod update;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use kira_core::{
    AgentDriver, AgentEvent, Effort, Message, ModelId, PermissionDecision, PermissionId,
    PermissionMode, PermissionRequest, Prompt, ProviderId, QuestionId, QuestionReply,
    QuestionRequest, Role, SessionConfig, SessionHandle, SessionId, SessionState, SubagentId,
};
use kira_git::{Removal, Repository};
use kira_storage::{NewSession, ProjectId, SessionRecord, Storage, TurnResult};
use tokio::{sync::broadcast, task::JoinSet};

pub use error::{Error, Result};
pub use leftover::{LeftoverState, LeftoverWorktree};
pub use overlap::Overlap;
pub use review::{Finding, Review};
pub use update::{Answered, Change, RunningSubagent, SessionUpdate, Workspace};

use crate::{
    child::{Child, Stop},
    guest::Guest,
    slot::{Connection, MAX_QUEUED, Slot},
};

/// Updates a slow subscriber can fall behind by before it starts missing them.
const UPDATE_BUFFER: usize = 1024;

/// How long a request for approval waits before it is denied.
pub const APPROVAL_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// Owns every running session. Cloning it is cheap and shares the sessions.
#[derive(Clone)]
pub struct SessionManager {
    shared: Arc<Shared>,
}

struct Shared {
    storage: Storage,
    drivers: HashMap<ProviderId, Arc<dyn AgentDriver>>,
    registry: Mutex<Registry>,
    /// Offers Kira's tools to the agents. `None` until one can use them, and once quitting.
    tool_server: tokio::sync::Mutex<Option<kira_mcp::Server>>,
    updates: broadcast::Sender<SessionUpdate>,
    approval_timeout: Duration,
    /// Where the worktrees of the children go, in one folder per project.
    worktrees: PathBuf,
    /// When each provider was last asked for the limits of its account.
    limits_asked: Mutex<HashMap<ProviderId, Instant>>,
}

/// Sessions used since the app started.
#[derive(Default)]
struct Registry {
    slots: HashMap<SessionId, Arc<Slot>>,
    /// Agents working on the tasks of each session, oldest first.
    children: HashMap<SessionId, Vec<Arc<Child>>>,
    /// Sessions whose agent can give tasks now.
    giving: HashSet<SessionId>,
    /// Guests working now, at most one per session.
    guests: HashMap<SessionId, Arc<Guest>>,
    folders: HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>,
    shutting_down: bool,
}

impl Shared {
    fn registry(&self) -> MutexGuard<'_, Registry> {
        self.registry.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn limits_asked(&self) -> MutexGuard<'_, HashMap<ProviderId, Instant>> {
        self.limits_asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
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
        slot.enter(state);
        let mut shown = slot.shown.lock().await;
        self.show(slot, &mut shown).await
    }

    /// Announces the state again if the children of the session changed it.
    async fn show_state(&self, slot: &Slot) -> Result<()> {
        let mut shown = slot.shown.lock().await;
        if self.state_to_show(slot) == *shown {
            return Ok(());
        }
        self.show(slot, &mut shown).await
    }

    async fn show(&self, slot: &Slot, shown: &mut SessionState) -> Result<()> {
        let state = self.state_to_show(slot);
        self.storage
            .set_session_state(slot.id.clone(), state)
            .await?;
        *shown = state;
        self.publish(&slot.id, Change::State { state });
        Ok(())
    }

    /// The state of the session's agent, together with its children's.
    fn state_to_show(&self, slot: &Slot) -> SessionState {
        let children = child::state_of(&self.children(&slot.id));
        match (slot.state(), children) {
            (SessionState::Waiting, _) | (_, Some(SessionState::Waiting)) => SessionState::Waiting,
            (SessionState::Done, Some(state)) => state,
            (state, _) => state,
        }
    }
}

impl SessionManager {
    /// A manager that can run sessions of the given providers. The agents that change files for
    /// another one get worktrees in `worktrees`, in one folder per project.
    pub fn new(storage: Storage, drivers: Vec<Arc<dyn AgentDriver>>, worktrees: PathBuf) -> Self {
        Self::with_approval_timeout(storage, drivers, worktrees, APPROVAL_TIMEOUT)
    }

    /// Like [`new`](Self::new), denying unanswered requests after `timeout`.
    pub fn with_approval_timeout(
        storage: Storage,
        drivers: Vec<Arc<dyn AgentDriver>>,
        worktrees: PathBuf,
        timeout: Duration,
    ) -> Self {
        let (updates, _) = broadcast::channel(UPDATE_BUFFER);
        Self {
            shared: Arc::new(Shared {
                storage,
                drivers: drivers.into_iter().map(|d| (d.id(), d)).collect(),
                registry: Mutex::default(),
                tool_server: tokio::sync::Mutex::default(),
                updates,
                approval_timeout: timeout,
                worktrees,
                limits_asked: Mutex::default(),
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
        let record = self.shared.storage.create_session(new).await?;
        self.shared.publish(&record.id, Change::Created);
        Ok(record)
    }

    /// Sends a message, starting or resuming the agent if it is not running.
    /// During a turn the message waits, in [`queued`](Self::queued), until the
    /// agent reads it: [`AgentEvent::PromptsRead`] says when.
    /// In a git folder, the files are saved first so the turn can be undone.
    /// Returns the id the message was stored with, which ties it to its restore
    /// point and to what the turn used.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist, its files cannot be saved, the
    /// agent cannot be started or reached, or the app is quitting.
    /// [`Error::Busy`] if too many messages are waiting.
    pub async fn send(&self, id: &SessionId, prompt: Prompt) -> Result<i64> {
        self.send_mentioning(id, prompt, &[]).await
    }

    /// Like [`send`](Self::send), for a message that mentions other agents, or another one like
    /// the session's own. The agent of the session gets the whole message and gives each of them
    /// its task. [`Change::NotStarted`] tells about those it gave nothing to.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send), [`Error::NoTools`] if the agent of the session cannot give tasks
    /// and [`Error::UnknownProvider`] if one of the mentioned agents cannot do them.
    pub async fn send_mentioning(
        &self,
        id: &SessionId,
        mut prompt: Prompt,
        mentions: &[ProviderId],
    ) -> Result<i64> {
        let record = self.shared.storage.session(id.clone()).await?;
        let mentions = self.checked_mentions(&record.provider, mentions).await?;
        if !prompt.images().is_empty() && !self.driver(&record.provider)?.capabilities().images {
            return Err(kira_core::Error::ImagesUnsupported.into());
        }
        let slot = self.slot(&record)?;
        let handle = self.connect(&slot, &record).await?;

        let folder = self.folder(&record.working_dir);
        // Held until the session counts as working, so a restore cannot start
        // in between.
        let _folder = folder.lock().await;
        if slot.queued().len() >= MAX_QUEUED {
            return Err(Error::Busy);
        }
        let snapshot = match self.save_files(&record).await {
            Ok(snapshot) => snapshot,
            // The agent may be writing the very files being read. The point saved before its
            // turn still undoes everything.
            Err(_) if slot.is_active() => None,
            // Nothing is sent if the files cannot be saved.
            Err(error) => return Err(error),
        };
        let message = self
            .shared
            .storage
            .append_message(
                id.clone(),
                Message {
                    role: Role::User,
                    text: history_text(&prompt),
                },
            )
            .await?;
        if let Some(snapshot) = snapshot {
            self.record_restore_point(id, message.id, snapshot).await?;
        }
        prompt.id = Some(message.id);
        if !mentions.is_empty() {
            prompt.text.push_str(&mentions::note(&mentions));
            slot.mention(message.id, mentions);
        }
        let waits = slot.accept(message.id);
        if !waits {
            // Before sending, so that a fast reply cannot be overwritten by it.
            self.shared.set_state(&slot, SessionState::Working).await?;
            let event = AgentEvent::PromptsRead {
                ids: vec![message.id],
            };
            self.shared.publish(id, Change::Event { event });
        }
        if let Err(error) = handle.send(&prompt).await {
            slot.forget_mentions(message.id);
            if waits {
                slot.unqueue(message.id);
            } else {
                self.shared.set_state(&slot, SessionState::Done).await?;
            }
            return Err(error.into());
        }
        Ok(message.id)
    }

    /// Messages sent during the turn that the agent has not read yet, oldest
    /// first.
    pub fn queued(&self, id: &SessionId) -> Vec<i64> {
        let slot = self.shared.registry().slots.get(id).cloned();
        slot.map(|slot| slot.queued()).unwrap_or_default()
    }

    /// Requests of a session waiting for the user, oldest first.
    pub fn pending_permissions(&self, id: &SessionId) -> Vec<PermissionRequest> {
        let slot = self.shared.registry().slots.get(id).cloned();
        let mut pending = slot
            .map(|slot| slot.pending_permissions())
            .unwrap_or_default();
        pending.extend(self.children_permissions(id));
        pending
    }

    /// Answers a request, letting the agent continue.
    ///
    /// # Errors
    ///
    /// Fails if the request is no longer pending or the agent cannot be
    /// reached.
    pub async fn respond(
        &self,
        id: &SessionId,
        request: &PermissionId,
        decision: PermissionDecision,
    ) -> Result<()> {
        if self.respond_to_child(id, request, decision).await? {
            return Ok(());
        }
        let unknown = || Error::Agent(kira_core::Error::UnknownPermissionRequest);
        let slot = self.shared.registry().slots.get(id).cloned();
        let slot = slot.ok_or_else(unknown)?;
        let handle = slot.handle().await.ok_or_else(unknown)?;
        // Taken first, so two answers cannot both reach the agent.
        let pending = slot.pending_permission(request).ok_or_else(unknown)?;
        if !slot.take_permission(request) {
            return Err(unknown());
        }
        let decision = if decision == PermissionDecision::AllowAlways {
            slot.allow_always(pending.tool);
            PermissionDecision::Allow
        } else {
            decision
        };
        answer(&self.shared, &slot, handle.as_ref(), request, decision).await
    }

    /// Questions of a session waiting for the user, oldest first.
    pub fn pending_questions(&self, id: &SessionId) -> Vec<QuestionRequest> {
        let slot = self.shared.registry().slots.get(id).cloned();
        let mut pending = slot
            .map(|slot| slot.pending_questions())
            .unwrap_or_default();
        pending.extend(self.children_questions(id));
        pending
    }

    /// Replies to the agent's questions. The answers stay in the history as a message of the
    /// user; if the agent was not paused, that message is also how it gets them, as with
    /// [`send`](Self::send). Returns the message, or `None` if the user
    /// declined or an agent working on a task asked.
    ///
    /// # Errors
    ///
    /// Fails if the questions are no longer pending, the answers do not match them, or the agent
    /// cannot be reached.
    pub async fn answer(
        &self,
        id: &SessionId,
        request: &QuestionId,
        reply: QuestionReply,
    ) -> Result<Option<Answered>> {
        // Only the child gets them: they are not part of this conversation.
        if self.answer_child(id, request, reply.clone()).await? {
            return Ok(None);
        }
        let unknown = || Error::Agent(kira_core::Error::UnknownQuestionRequest);
        let slot = self.shared.registry().slots.get(id).cloned();
        let slot = slot.ok_or_else(unknown)?;
        let pending = slot.pending_question(request).ok_or_else(unknown)?;
        let reply = reply.checked(&pending.questions)?;
        // Taken first, so two answers cannot both reach the agent.
        if !slot.take_question(request) {
            return Err(unknown());
        }
        let text = reply.as_message(&pending.questions);

        if !pending.blocking {
            if slot.is_unblocked() {
                self.shared.set_state(&slot, SessionState::Working).await?;
            }
            let Some(text) = text else { return Ok(None) };
            return match self.send(id, text.as_str().into()).await {
                Ok(message_id) => Ok(Some(Answered { message_id, text })),
                Err(error) => {
                    // Nothing expires here: the user can try again.
                    slot.add_question(pending, Instant::now());
                    Err(error)
                }
            };
        }

        let handle = slot.handle().await.ok_or_else(unknown)?;
        let answered = match text {
            Some(text) => {
                let message = Message {
                    role: Role::User,
                    text: text.clone(),
                };
                let stored = self.shared.storage.append_message(id.clone(), message);
                // The agent is waiting, so it gets the answers even if they cannot be saved.
                Some((stored.await, text))
            }
            None => None,
        };
        reply_to(&self.shared, &slot, handle.as_ref(), request, &reply).await?;
        let Some((stored, text)) = answered else {
            return Ok(None);
        };
        let message_id = stored?.id;
        Ok(Some(Answered { message_id, text }))
    }

    /// Stops one running subagent of a session; the session goes on. The agent reports the
    /// subagent as finished.
    ///
    /// # Errors
    ///
    /// [`kira_core::Error::StopSubagentUnsupported`] if the provider cannot do it,
    /// [`Error::Agent`] with [`kira_core::Error::SessionClosed`] if no subagent with that id is
    /// running, or an error if the agent cannot be reached.
    pub async fn stop_subagent(&self, id: &SessionId, subagent: &SubagentId) -> Result<()> {
        if self.stop_child(id, subagent).await {
            return Ok(());
        }
        let closed = || Error::Agent(kira_core::Error::SessionClosed);
        let slot = self.shared.registry().slots.get(id).cloned();
        let slot = slot.ok_or_else(closed)?;
        if !slot.has_subagent(subagent) {
            return Err(closed());
        }
        let handle = slot.handle().await.ok_or_else(closed)?;
        Ok(handle.stop_subagent(subagent).await?)
    }

    /// Changes the model, permission mode and effort. A running agent is
    /// restarted with them on the next message.
    ///
    /// # Errors
    ///
    /// [`Error::Busy`] during a turn, or if the provider does not support the
    /// mode or the effort.
    pub async fn set_settings(
        &self,
        id: &SessionId,
        model: ModelId,
        permission_mode: PermissionMode,
        effort: Option<Effort>,
    ) -> Result<()> {
        let record = self.shared.storage.session(id.clone()).await?;
        let capabilities = self.driver(&record.provider)?.capabilities();
        if !capabilities.permission_modes.contains(&permission_mode) {
            return Err(kira_core::Error::UnsupportedPermissionMode(permission_mode).into());
        }
        if effort.is_some_and(|effort| !capabilities.efforts.contains(&effort)) {
            return Err(kira_core::Error::UnsupportedEffort.into());
        }
        let slot = self.shared.registry().slots.get(id).cloned();
        // Restarting the agent would end its children.
        if slot.is_some_and(|slot| slot.is_active()) || !self.shared.children(id).is_empty() {
            return Err(Error::Busy);
        }
        self.stop(id).await?;
        Ok(self
            .shared
            .storage
            .set_session_settings(id.clone(), model, permission_mode, effort)
            .await?)
    }

    /// Stops a session's agent. The conversation is kept and the next message
    /// resumes it. Stopping an idle session does nothing.
    ///
    /// Messages the agent had not read leave the history, since the
    /// conversation goes on without them. Returns their ids, so the user can
    /// get them back.
    ///
    /// # Errors
    ///
    /// Fails if the agent cannot be terminated or the state cannot be saved.
    pub async fn stop(&self, id: &SessionId) -> Result<Vec<i64>> {
        let Some(slot) = self.shared.registry().slots.get(id).cloned() else {
            return Ok(Vec::new());
        };
        let unread = stop_slot(&self.shared, &slot).await?;
        if !unread.is_empty() {
            self.withdraw(&slot, unread.clone()).await?;
        }
        Ok(unread)
    }

    /// Stops a session and deletes its history. A session that works in a
    /// worktree of its own takes the worktree with it, and so do its tasks; the
    /// branches and their commits stay. The project folder is never touched.
    ///
    /// Nothing is deleted if the worktree cannot be removed, so the session
    /// stays to try again.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist or cannot be stopped or deleted.
    /// With [`Removal::Safe`], [`kira_git::Error::UncommittedChanges`] or
    /// [`kira_git::Error::UnreferencedCommits`] if the worktree holds work that
    /// would be lost. Pass [`Removal::DiscardChanges`] only after the user
    /// confirmed it.
    pub async fn delete(&self, id: &SessionId, removal: Removal) -> Result<()> {
        let record = self.shared.storage.session(id.clone()).await?;
        self.stop_guest(id).await;
        self.stop(id).await?;
        let project = self.shared.storage.projects().await?;
        let project = project
            .iter()
            .find(|project| project.id == record.project_id);
        let mut folders = self.shared.storage.task_worktrees(id.clone()).await?;
        folders.push(record.working_dir);
        let worktrees = match project {
            Some(project) => {
                self.worktrees_to_remove(&project.path, &folders, removal)
                    .await?
            }
            None => Vec::new(),
        };
        // Before anything else, so a refusal leaves the session untouched.
        for (repository, path) in &worktrees {
            repository.remove_worktree(path, removal).await?;
        }
        let refs = worktrees
            .into_iter()
            .next()
            .map(|(repository, _)| repository);
        self.delete_restore_points(id, refs).await?;
        self.shared.storage.delete_session(id.clone()).await?;
        let mut registry = self.shared.registry();
        registry.slots.remove(id);
        Ok(())
    }

    /// Subagents currently running in a session, oldest first, and then the agents working on
    /// its tasks.
    pub fn subagents(&self, id: &SessionId) -> Vec<RunningSubagent> {
        let slot = self.shared.registry().slots.get(id).cloned();
        let mut running = slot
            .map(|slot| slot.running_subagents())
            .unwrap_or_default();
        running.extend(self.running_children(id));
        running
    }

    /// How many sessions are in the middle of something. Quitting should ask
    /// for confirmation when this is not zero.
    pub fn active_sessions(&self) -> usize {
        let registry = self.shared.registry();
        let working = registry.slots.values().filter(|slot| slot.is_active());
        let active: HashSet<_> = working
            .map(|slot| &slot.id)
            .chain(registry.guests.keys())
            .chain(registry.children.keys())
            .collect();
        active.len()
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
        let (slots, guests, children): (Vec<_>, Vec<_>, Vec<_>) = {
            let mut registry = self.shared.registry();
            registry.shutting_down = true;
            (
                registry.slots.values().cloned().collect(),
                registry.guests.values().cloned().collect(),
                registry.children.values().flatten().cloned().collect(),
            )
        };
        // First, so that no agent asks for anything while they stop.
        self.close_tools().await;
        // Together, so quitting takes as long as the slowest one.
        let mut stopping = JoinSet::new();
        for slot in slots {
            let shared = Arc::clone(&self.shared);
            stopping.spawn(async move { stop_slot(&shared, &slot).await });
        }
        for guest in guests {
            stopping.spawn(async move {
                guest.stop().await;
                Ok(Vec::new())
            });
        }
        // Those of an agent that ended by itself are not stopped with it.
        for child in children {
            stopping.spawn(async move {
                child.stop(Stop::Interrupted).await;
                Ok(Vec::new())
            });
        }
        let mut outcome = Ok(());
        while let Some(joined) = stopping.join_next().await {
            let stopped = joined.unwrap_or(Err(Error::Interrupted));
            // What was not read stays in the history: nobody is left to give it back to.
            outcome = outcome.and(stopped.map(drop));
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
        let tools = if driver.capabilities().tools {
            self.open_tools(&record.id).await
        } else {
            None
        };
        let config = SessionConfig {
            tools: tools.as_ref().map(|access| access.server().clone()),
            working_dir: record.working_dir.clone(),
            model: record.model.clone(),
            permission_mode: record.permission_mode,
            effort: record.effort,
            spent_usd: self
                .shared
                .storage
                .session_usage(record.id.clone())
                .await?
                .cost_usd
                .unwrap_or(0.0),
        };
        let session = match &record.resume_token {
            Some(token) => driver.resume(token.clone(), config).await?,
            None => driver.start(config).await?,
        };
        let handle: Arc<dyn SessionHandle> = Arc::from(session.handle);
        let generation = slot.next_generation();
        if tools.is_some() {
            self.shared.attach_children(&record.id);
        }
        *connection = Some(Connection {
            handle: Arc::clone(&handle),
            generation,
            _tools: tools,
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

/// The message as saved. Images are not stored, only that they were there.
fn history_text(prompt: &Prompt) -> String {
    let mut text = prompt.text.clone();
    for number in 1..=prompt.images().len() {
        let marker = format!("[Image #{number}]");
        if !text.contains(&marker) {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&marker);
        }
    }
    text
}

/// The project's repository and the worktree at `working_dir`, if the session
/// works in one of its own. `None` for the project folder, a folder that is
/// gone or one that is not a worktree of the project.
async fn own_worktree(project: &Path, working_dir: &Path) -> Result<Option<(Repository, PathBuf)>> {
    let (Ok(project_dir), Ok(folder)) = (project.canonicalize(), working_dir.canonicalize()) else {
        return Ok(None);
    };
    if project_dir == folder {
        return Ok(None);
    }
    let repository = match Repository::open(&project_dir).await {
        Ok(repository) => repository,
        Err(kira_git::Error::NotARepository(_) | kira_git::Error::NotInstalled(_)) => {
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
    };
    let found = repository
        .worktrees()
        .await?
        .into_iter()
        .any(|tree| !tree.main && tree.path.canonicalize().is_ok_and(|path| path == folder));
    Ok(found.then_some((repository, folder)))
}

/// Ends a session's agent. Returns the messages it never read.
async fn stop_slot(shared: &Shared, slot: &Slot) -> Result<Vec<i64>> {
    let (open, children) = {
        let mut connection = slot.connection.lock().await;
        let Some(open) = connection.take() else {
            return Ok(Vec::new());
        };
        // Makes the listener of this connection stop changing the session.
        slot.next_generation();
        (open, shared.detach_children(&slot.id))
    };
    let reason = if shared.registry().shutting_down {
        Stop::Interrupted
    } else {
        Stop::Session
    };
    let (stopped, ()) = tokio::join!(open.handle.stop(), child::stop_all(children, reason));
    // The statistics must not get in the way of stopping.
    let _ = slot::save_turn(shared, slot, TurnResult::Stopped).await;
    let unread = slot.clear_activity();
    shared.set_state(slot, SessionState::Done).await?;
    stopped?;
    Ok(unread)
}

/// Sends an answer for a request already taken from the pending ones.
async fn answer(
    shared: &Shared,
    slot: &Slot,
    handle: &dyn SessionHandle,
    request: &PermissionId,
    decision: PermissionDecision,
) -> Result<()> {
    // Before answering, so that a turn that ends right away stays ended.
    if slot.is_unblocked() {
        shared.set_state(slot, SessionState::Working).await?;
    }
    Ok(handle.respond(request, decision).await?)
}

/// Sends the reply to questions already taken from the pending ones.
async fn reply_to(
    shared: &Shared,
    slot: &Slot,
    handle: &dyn SessionHandle,
    request: &QuestionId,
    reply: &QuestionReply,
) -> Result<()> {
    // Before answering, so that a turn that ends right away stays ended.
    if slot.is_unblocked() {
        shared.set_state(slot, SessionState::Working).await?;
    }
    Ok(handle.answer(request, reply).await?)
}

/// Denies the requests and declines the questions nobody answered in time.
async fn deny_expired(shared: &Shared, slot: &Slot) {
    let Some(handle) = slot.handle().await else {
        return;
    };
    for id in slot.take_expired() {
        // A failure means the agent is gone, and with it the request.
        let _ = answer(shared, slot, handle.as_ref(), &id, PermissionDecision::Deny).await;
        let event = AgentEvent::PermissionCancelled { id };
        shared.publish(&slot.id, Change::Event { event });
    }
    for id in slot.take_expired_questions() {
        let _ = reply_to(shared, slot, handle.as_ref(), &id, &QuestionReply::Declined).await;
        let event = AgentEvent::QuestionsCancelled { id };
        shared.publish(&slot.id, Change::Event { event });
    }
}
