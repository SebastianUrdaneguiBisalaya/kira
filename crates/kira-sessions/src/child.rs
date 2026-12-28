//! Children: agents that do the tasks the agent of a session gives.
//!
//! A child is a process of its own that knows only its task. What it needs from the user is asked
//! in the session of its parent, and what it ends with is sent to the parent.

use std::{
    collections::HashSet,
    fmt::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicI64, Ordering},
    },
    time::{Duration, Instant},
};

use kira_core::{
    AgentDriver, AgentEvent, PermissionDecision, PermissionId, PermissionMode, PermissionRequest,
    Prompt, ProviderId, QuestionId, QuestionReply, QuestionRequest, Role, SessionConfig,
    SessionHandle, SessionId, SessionState, Subagent, SubagentId,
};
use kira_git::{Removal, Repository};
use kira_storage::{NewTask, SessionRecord, TaskState, TaskSummary, Turn, TurnResult};
use tokio::{
    sync::{mpsc, watch},
    time::sleep_until,
};

use crate::{
    Change, Error, Result, RunningSubagent, SessionManager, Shared,
    guest::Answer,
    slot::{Measured, Slot, is_work},
};

/// Children of one session that can work at once. Each is a process of its own.
pub(crate) const MAX_WORKING: usize = 4;
/// Characters of a result given to the parent, which has to fit in its context.
const MAX_RESULT: usize = 40_000;
/// How long a child is kept after a turn that ended without reading what it was sent, since
/// another one should start.
const NEXT_TURN: Duration = Duration::from_secs(10);
/// Answers of the user on their way to a child.
const REPLY_BUFFER: usize = 8;

/// Said before a task, since the agent that does it knows nothing else.
const ROLE: &str = "Another coding agent gives you this task. Your last message is the result it \
                    gets.";
const ONLY_READ: &str = " Only read: do not change files or anything else.";
/// The task may name files by their path in the folder of whoever gives it.
const OWN_COPY: &str = " Your current folder is your own copy of the project. Change files only \
                        there: if the task names one by its path in another copy, change the same \
                        file in yours.";

/// Why a child is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// Its parent cancelled the task.
    Parent,
    /// The user stopped only this child, so its parent has to know.
    User,
    /// The user stopped the session.
    Session,
    /// Kira quits or its parent ended by itself.
    Interrupted,
}

/// What the user answered to a child.
enum Reply {
    Permission(PermissionRequest, PermissionDecision),
    Questions(QuestionRequest, QuestionReply),
}

/// What a child waits for, each with when it expires. The ids are the ones the user sees.
#[derive(Default)]
struct Asks {
    permissions: Vec<(PermissionRequest, Instant)>,
    questions: Vec<(QuestionRequest, Instant)>,
}

impl Asks {
    /// Something pauses the child until the user answers.
    fn is_blocking(&self) -> bool {
        !self.permissions.is_empty() || self.questions.iter().any(|(asked, _)| asked.blocking)
    }

    fn next_deadline(&self) -> Option<Instant> {
        let permissions = self.permissions.iter().map(|(_, deadline)| *deadline);
        let questions = self.questions.iter().map(|(_, deadline)| *deadline);
        permissions.chain(questions).min()
    }

    fn take_permission(&mut self, id: &PermissionId) -> Option<PermissionRequest> {
        let mut permissions = self.permissions.iter();
        let place = permissions.position(|(request, _)| &request.id == id)?;
        Some(self.permissions.remove(place).0)
    }

    fn take_question(&mut self, id: &QuestionId) -> Option<QuestionRequest> {
        let mut questions = self.questions.iter();
        let place = questions.position(|(request, _)| &request.id == id)?;
        Some(self.questions.remove(place).0)
    }
}

/// A child that is working.
pub(crate) struct Child {
    /// 0 until its task is stored.
    id: AtomicI64,
    agent: ProviderId,
    title: String,
    started: Instant,
    /// Changes files in the folder of the session, for lack of git.
    in_folder: bool,
    asks: Mutex<Asks>,
    /// What it wrote so far.
    answer: Mutex<Answer>,
    replies: mpsc::Sender<Reply>,
    /// Set to ask it to stop.
    stop: watch::Sender<Option<Stop>>,
    /// Closes once its process is gone and its result is saved.
    ended: watch::Receiver<()>,
}

impl Child {
    pub(crate) fn id(&self) -> i64 {
        self.id.load(Ordering::Relaxed)
    }

    fn subagent_id(&self) -> SubagentId {
        SubagentId::new(format!("kira-task-{}", self.id()))
    }

    fn subagent(&self) -> Subagent {
        Subagent {
            id: self.subagent_id(),
            name: self.title.clone(),
            agent: Some(self.agent.clone()),
        }
    }

    fn asks(&self) -> MutexGuard<'_, Asks> {
        self.asks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn answer(&self) -> MutexGuard<'_, Answer> {
        self.answer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The id the user sees for a request: agents choose theirs, and two can choose the same.
    fn shown_id(&self, id: &str) -> String {
        format!("kira-task-{}:{id}", self.id())
    }

    /// The child's own id for a request.
    fn own_id<'a>(&self, shown: &'a str) -> &'a str {
        shown.split_once(':').map_or(shown, |(_, own)| own)
    }

    /// Hands over an answer to something the child waits for, taken by `take`. Both at once: two
    /// answers cannot reach the agent, and it cannot end in between. `false` if it was no longer
    /// waiting.
    async fn reply(&self, take: impl FnOnce(&mut Asks) -> Option<Reply>) -> bool {
        let Ok(place) = self.replies.reserve().await else {
            return false;
        };
        let mut asks = self.asks();
        take(&mut asks).map(|reply| place.send(reply)).is_some()
    }

    /// Asks it to stop, without waiting. The first reason stays.
    pub(crate) fn ask_to_stop(&self, reason: Stop) {
        self.stop.send_if_modified(|stop| {
            let first = stop.is_none();
            stop.get_or_insert(reason);
            first
        });
    }

    /// Stops it and waits until nothing of it is left running.
    pub(crate) async fn stop(&self, reason: Stop) {
        self.ask_to_stop(reason);
        let mut ended = self.ended.clone();
        // Nothing is ever sent: it fails when the child drops its end.
        while ended.changed().await.is_ok() {}
    }
}

/// Stops children together, waiting until nothing of them is left running.
pub(crate) async fn stop_all(children: Vec<Arc<Child>>, reason: Stop) {
    for child in &children {
        child.ask_to_stop(reason);
    }
    for child in children {
        child.stop(reason).await;
    }
}

/// The place of a child among those working, given back when dropped.
struct Place {
    shared: Arc<Shared>,
    slot: Arc<Slot>,
    child: Arc<Child>,
    replies: mpsc::Receiver<Reply>,
    stopped: watch::Receiver<Option<Stop>>,
    /// Tells that it ended by being dropped, after the place is free.
    _ending: watch::Sender<()>,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut registry = self.shared.registry();
        if let Some(children) = registry.children.get_mut(&self.slot.id) {
            children.retain(|child| !Arc::ptr_eq(child, &self.child));
            if children.is_empty() {
                registry.children.remove(&self.slot.id);
            }
        }
    }
}

/// How the work of a child ended.
struct Outcome {
    state: TaskState,
    text: String,
    error: Option<String>,
}

/// The git worktree of a child.
struct Tree {
    /// Where the worktree belongs to.
    repository: Repository,
    path: PathBuf,
    branch: String,
}

impl Shared {
    /// Lets the agent of a session give tasks.
    pub(crate) fn attach_children(&self, session: &SessionId) {
        self.registry().giving.insert(session.clone());
    }

    /// Stops the agent of a session from giving tasks. Returns those still working, to be
    /// stopped. Both at once, so that no task starts in between.
    pub(crate) fn detach_children(&self, session: &SessionId) -> Vec<Arc<Child>> {
        let mut registry = self.registry();
        registry.giving.remove(session);
        registry.children.get(session).cloned().unwrap_or_default()
    }

    /// The children of a session that are working, oldest first.
    pub(crate) fn children(&self, session: &SessionId) -> Vec<Arc<Child>> {
        let registry = self.registry();
        let children = registry.children.get(session).into_iter().flatten();
        children.filter(|child| child.id() > 0).cloned().collect()
    }

    fn publish_event(&self, session: &SessionId, event: AgentEvent) {
        self.publish(session, Change::Event { event });
    }
}

impl SessionManager {
    pub(crate) fn running_children(&self, session: &SessionId) -> Vec<RunningSubagent> {
        let children = self.shared.children(session).into_iter();
        children
            .map(|child| RunningSubagent {
                subagent: child.subagent(),
                elapsed: child.started.elapsed(),
            })
            .collect()
    }

    pub(crate) fn children_permissions(&self, session: &SessionId) -> Vec<PermissionRequest> {
        let mut pending = Vec::new();
        for child in self.shared.children(session) {
            let asks = child.asks();
            pending.extend(asks.permissions.iter().map(|(request, _)| request.clone()));
        }
        pending
    }

    pub(crate) fn children_questions(&self, session: &SessionId) -> Vec<QuestionRequest> {
        let mut pending = Vec::new();
        for child in self.shared.children(session) {
            let asks = child.asks();
            pending.extend(asks.questions.iter().map(|(request, _)| request.clone()));
        }
        pending
    }

    /// Stops the agent of a task, for the user. The agent that gave the task is told. Does nothing
    /// if it already ended.
    pub async fn stop_task(&self, session: &SessionId, task: i64) {
        let mut children = self.shared.children(session).into_iter();
        if let Some(child) = children.find(|child| child.id() == task) {
            child.stop(Stop::User).await;
        }
    }

    /// Stops one child of a session. `false` if it is not one of its children.
    pub(crate) async fn stop_child(&self, session: &SessionId, id: &SubagentId) -> bool {
        let mut children = self.shared.children(session).into_iter();
        let Some(child) = children.find(|child| &child.subagent_id() == id) else {
            return false;
        };
        child.stop(Stop::User).await;
        true
    }

    /// Answers a request of a child. `false` if no child waits for it.
    pub(crate) async fn respond_to_child(
        &self,
        session: &SessionId,
        request: &PermissionId,
        decision: PermissionDecision,
    ) -> Result<bool> {
        for child in self.shared.children(session) {
            let answered = child.reply(|asks| {
                let request = asks.take_permission(request)?;
                Some(Reply::Permission(request, decision))
            });
            if answered.await {
                self.show_children(session).await?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Replies to the questions of a child. `false` if no child asked them.
    pub(crate) async fn answer_child(
        &self,
        session: &SessionId,
        request: &QuestionId,
        reply: QuestionReply,
    ) -> Result<bool> {
        for child in self.shared.children(session) {
            let asked = {
                let asks = child.asks();
                let mut questions = asks.questions.iter().map(|(asked, _)| asked);
                questions.find(|asked| &asked.id == request).cloned()
            };
            let Some(asked) = asked else { continue };
            // Checked before taking them, so that the user can correct the answers.
            let reply = reply.checked(&asked.questions)?;
            let answered = child
                .reply(|asks| Some(Reply::Questions(asks.take_question(request)?, reply)))
                .await;
            self.show_children(session).await?;
            return Ok(answered);
        }
        Ok(false)
    }

    /// Shows the state of a session after one of its children was answered.
    async fn show_children(&self, session: &SessionId) -> Result<()> {
        let slot = self.shared.registry().slots.get(session).cloned();
        match slot {
            Some(slot) => self.shared.show_state(&slot).await,
            None => Ok(()),
        }
    }

    /// Starts a child. Returns the id of its task at once.
    pub(crate) async fn start_child(
        &self,
        record: SessionRecord,
        driver: Arc<dyn AgentDriver>,
        task: NewTask,
    ) -> Result<i64> {
        let repository = if task.changes_files {
            match Repository::open(&record.working_dir).await {
                Ok(repository) => Some(repository),
                Err(kira_git::Error::NotARepository(_) | kira_git::Error::NotInstalled(_)) => None,
                Err(error) => return Err(error.into()),
            }
        } else {
            None
        };
        let in_folder = task.changes_files && repository.is_none();
        let place = self.place(&record.id, &task, in_folder)?;
        let summary = self
            .shared
            .storage
            .add_task(record.id.clone(), task.clone())
            .await?;
        let id = summary.id;
        place.child.id.store(id, Ordering::Relaxed);
        place.slot.was_started(&task.agent);
        let started = Change::Task {
            task: summary.clone(),
        };
        self.shared.publish(&record.id, started);
        let subagent = place.child.subagent();
        self.shared
            .publish_event(&record.id, AgentEvent::SubagentStarted { subagent });
        let manager = self.clone();
        tokio::spawn(async move {
            manager
                .work(place, record, driver, task, summary, repository)
                .await;
        });
        Ok(id)
    }

    /// Takes the place of a child, so that quitting finds it.
    fn place(&self, session: &SessionId, task: &NewTask, in_folder: bool) -> Result<Place> {
        let (stop, stopped) = watch::channel(None);
        let (ending, ended) = watch::channel(());
        let (replies, answered) = mpsc::channel(REPLY_BUFFER);
        let child = Arc::new(Child {
            id: AtomicI64::new(0),
            agent: task.agent.clone(),
            title: task.title.clone(),
            started: Instant::now(),
            in_folder,
            asks: Mutex::default(),
            answer: Mutex::default(),
            replies,
            stop,
            ended,
        });
        let mut registry = self.shared.registry();
        if registry.shutting_down {
            return Err(Error::ShuttingDown);
        }
        // Its parent stopped while it was asking.
        if !registry.giving.contains(session) {
            return Err(kira_core::Error::SessionClosed.into());
        }
        let slot = registry.slots.get(session).cloned();
        let slot = slot.ok_or(kira_core::Error::SessionClosed)?;
        let children = registry.children.entry(session.clone()).or_default();
        if children.len() >= MAX_WORKING {
            return Err(Error::TooManyTasks);
        }
        if in_folder && children.iter().any(|child| child.in_folder) {
            return Err(Error::FolderTaken);
        }
        children.push(Arc::clone(&child));
        drop(registry);
        Ok(Place {
            shared: Arc::clone(&self.shared),
            slot,
            child,
            replies: answered,
            stopped,
            _ending: ending,
        })
    }

    /// Runs a child from start to end, leaving no process.
    async fn work(
        &self,
        mut place: Place,
        record: SessionRecord,
        driver: Arc<dyn AgentDriver>,
        task: NewTask,
        mut summary: TaskSummary,
        repository: Option<Repository>,
    ) {
        let shared = &self.shared;
        let id = place.child.id();
        // A failure here only leaves the state shown behind until the next change.
        let _ = shared.show_state(&place.slot).await;

        let mut tree = None;
        let outcome = self
            .run_child(
                &mut place,
                &record,
                driver.as_ref(),
                &task,
                repository,
                &mut tree,
            )
            .await;
        let kept = match tree {
            Some(tree) => settle_tree(shared, id, tree).await,
            None => None,
        };
        cancel_asks(shared, &place, true);
        let text = (!outcome.text.trim().is_empty()).then(|| outcome.text.clone());
        let saved = shared
            .storage
            .finish_task(id, outcome.state, text, outcome.error.clone());
        // Opening Kira again settles one that could not be saved.
        let _ = saved.await;
        summary.state = outcome.state;
        summary.error.clone_from(&outcome.error);
        summary.branch = kept.as_ref().map(|kept| kept.branch.clone());
        shared.publish(&record.id, Change::Task { task: summary });
        let event = AgentEvent::SubagentFinished {
            id: place.child.subagent_id(),
        };
        shared.publish_event(&record.id, event);

        let reason = *place.stopped.borrow();
        let slot = Arc::clone(&place.slot);
        if matches!(reason, None | Some(Stop::User)) {
            let message = report(id, &task, &driver.name(), &outcome, kept.as_ref());
            self.deliver(place, message).await;
        } else {
            drop(place);
        }
        let _ = shared.show_state(&slot).await;
    }

    /// Sends the result of a child to its parent, which starts a turn if it had ended its own.
    async fn deliver(&self, place: Place, message: String) {
        let slot = Arc::clone(&place.slot);
        let folder = self.folder(&slot.working_dir);
        // As with a message of the user: no restore can start in between.
        let _folder = folder.lock().await;
        let Some(handle) = slot.handle().await else {
            return;
        };
        let begins = !slot.is_active();
        if begins {
            let _ = self.shared.set_state(&slot, SessionState::Working).await;
        }
        // Free before the parent knows, so that it can start another at once.
        drop(place);
        if handle.send(&message.as_str().into()).await.is_err() && begins {
            let _ = self.shared.set_state(&slot, SessionState::Done).await;
        }
    }

    async fn run_child(
        &self,
        place: &mut Place,
        record: &SessionRecord,
        driver: &dyn AgentDriver,
        task: &NewTask,
        repository: Option<Repository>,
        tree: &mut Option<Tree>,
    ) -> Outcome {
        let mut stopped = place.stopped.clone();
        let mut handle = None;
        let mut measured = Measured::default();
        let ended = tokio::select! {
            () = async { let _ = stopped.wait_for(Option::is_some).await; } => None,
            ended = async {
                let folder = match repository {
                    Some(repository) => {
                        self.add_tree(place.child.id(), record, repository, tree).await?
                    }
                    None => record.working_dir.clone(),
                };
                let own_copy = folder != record.working_dir;
                let config = SessionConfig {
                    working_dir: folder,
                    model: task.model.clone(),
                    permission_mode: child_mode(record, driver, task.changes_files)?,
                    effort: task.effort,
                    spent_usd: 0.0,
                    // So it cannot start other agents.
                    tools: None,
                };
                let session = driver.start(config).await?;
                // Left with the caller, who stops it however this ends.
                let handle = handle.insert(session.handle);
                converse(
                    &self.shared,
                    task,
                    place,
                    handle.as_ref(),
                    session.events,
                    &told(task, own_copy),
                    &mut measured,
                )
                .await
            } => Some(ended),
        };
        let result = match &ended {
            Some(Ok(())) => TurnResult::Completed,
            Some(Err(_)) => TurnResult::Failed,
            None => TurnResult::Stopped,
        };
        if let Some(handle) = handle {
            // Its process is gone in any case; the result matters more than how it ended.
            let _ = handle.stop().await;
            let (usage, worked) = measured.finish();
            let turn = Turn {
                provider: task.agent.clone(),
                model: task.model.clone(),
                usage,
                duration: Some(worked),
                result: Some(result),
            };
            // The statistics must not cost the user the result.
            let _ = self
                .shared
                .storage
                .record_turn(record.id.clone(), turn)
                .await;
        }
        let (state, error) = match ended {
            Some(Ok(())) => (TaskState::Done, None),
            Some(Err(error)) => (TaskState::Failed, Some(error.to_string())),
            None if *place.stopped.borrow() == Some(Stop::Interrupted) => {
                (TaskState::Interrupted, None)
            }
            None => (TaskState::Cancelled, None),
        };
        Outcome {
            state,
            text: place.child.answer().text().to_owned(),
            error,
        }
    }

    /// Creates the worktree of a child, at the last commit of its parent's folder. Returns the
    /// folder to work in: the same one inside the repository as its parent's.
    async fn add_tree(
        &self,
        id: i64,
        record: &SessionRecord,
        repository: Repository,
        tree: &mut Option<Tree>,
    ) -> Result<PathBuf> {
        let branch = format!("kira/task-{id}");
        let project = self.shared.worktrees.join(&record.project_id.0);
        let path = project.join(format!("kira-task-{id}"));
        // Before it exists, so that it is never left without anybody knowing.
        self.shared
            .storage
            .set_task_folder(id, Some(path.clone()), Some(branch.clone()))
            .await?;
        let inside = inside(repository.root(), &record.working_dir);
        let added = tree.insert(Tree {
            repository,
            path,
            branch,
        });
        let created = added
            .repository
            .add_worktree(&added.path, &added.branch)
            .await;
        if let Err(error) = created {
            // What is there, if anything, is not this child's.
            *tree = None;
            self.shared.storage.set_task_folder(id, None, None).await?;
            return Err(error.into());
        }
        // The last commit may not have the folder.
        Ok(match inside {
            Some(inside) if added.path.join(&inside).is_dir() => added.path.join(inside),
            _ => added.path.clone(),
        })
    }
}

/// Where a folder is inside a repository. `None` for the top of it.
fn inside(root: &Path, folder: &Path) -> Option<PathBuf> {
    let (root, folder) = (root.canonicalize().ok()?, folder.canonicalize().ok()?);
    let inside = folder.strip_prefix(root).ok()?;
    (!inside.as_os_str().is_empty()).then(|| inside.to_path_buf())
}

/// Never more than its parent can do.
fn child_mode(
    record: &SessionRecord,
    driver: &dyn AgentDriver,
    changes_files: bool,
) -> Result<PermissionMode> {
    if !changes_files {
        return Ok(PermissionMode::Plan);
    }
    let modes = driver.capabilities().permission_modes;
    // Asking is always allowed: the user decides.
    let mut wanted = [record.permission_mode, PermissionMode::Ask].into_iter();
    let found = wanted.find(|mode| modes.contains(mode));
    found.ok_or_else(|| kira_core::Error::UnsupportedPermissionMode(PermissionMode::Ask).into())
}

/// What a child is told.
fn told(task: &NewTask, own_copy: bool) -> Prompt {
    let limits = match (task.changes_files, own_copy) {
        (false, _) => ONLY_READ,
        (true, true) => OWN_COPY,
        (true, false) => "",
    };
    format!("{ROLE}{limits}\n\n{}", task.prompt).as_str().into()
}

/// Removes the worktree of a child that ended if it holds nothing, and its branch if it has no
/// commits. Returns what stays.
async fn settle_tree(shared: &Shared, id: i64, tree: Tree) -> Option<Kept> {
    let removed = tree
        .repository
        .remove_worktree(&tree.path, Removal::Safe)
        .await
        .is_ok();
    // One cut short while it was created may have left no folder.
    let folder = (!removed && tree.path.exists()).then_some(tree.path);
    let merged = folder.is_none()
        && tree
            .repository
            .delete_merged_branch(&tree.branch)
            .await
            .is_ok();
    let branch = (folder.is_some() || (removed && !merged)).then_some(tree.branch);
    let _ = shared
        .storage
        .set_task_folder(id, folder.clone(), branch.clone())
        .await;
    branch.map(|branch| Kept { folder, branch })
}

/// The changes a child left.
struct Kept {
    /// Its worktree, if it has changes without a commit.
    folder: Option<PathBuf>,
    branch: String,
}

/// What the parent is told when a child ends.
fn report(id: i64, task: &NewTask, agent: &str, outcome: &Outcome, kept: Option<&Kept>) -> String {
    let mut text = format!(
        "This message comes from Kira, not from the user. Task {id} (\"{}\"), given to {agent}, ",
        task.title
    );
    // Writing to a string cannot fail.
    let _ = match (outcome.state, &outcome.error) {
        (TaskState::Done, _) => write!(text, "is done."),
        (_, Some(error)) => write!(text, "failed: {error}"),
        _ => write!(text, "was stopped by the user."),
    };
    if task.changes_files {
        let _ = match kept {
            Some(Kept {
                folder: Some(folder),
                branch,
            }) => write!(
                text,
                "\n\nIts changes are in the git worktree {}, on the branch {branch}. Some have no \
                 commit. They are not in your folder yet.",
                folder.display()
            ),
            Some(Kept {
                folder: None,
                branch,
            }) => write!(
                text,
                "\n\nIts changes are committed on the branch {branch}. They are not in your \
                 folder yet."
            ),
            None => Ok(()),
        };
    }
    if !outcome.text.trim().is_empty() {
        let _ = write!(text, "\n\nWhat it wrote:\n\n{}", shorten(&outcome.text));
    } else if outcome.state == TaskState::Done {
        text.push_str("\n\nIt wrote no result.");
    }
    text
}

/// As much of a result as is given to the parent.
pub(crate) fn shorten(text: &str) -> String {
    match text.char_indices().nth(MAX_RESULT) {
        Some((end, _)) => format!("{} […]", &text[..end]),
        None => text.to_owned(),
    }
}

/// Forgets what a child waits for: everything, or only what paused it.
fn cancel_asks(shared: &Shared, place: &Place, all: bool) {
    let (permissions, questions) = {
        let mut asks = place.child.asks();
        let mut questions = Vec::new();
        asks.questions.retain(|(request, _)| {
            let cancelled = all || request.blocking;
            if cancelled {
                questions.push(request.id.clone());
            }
            !cancelled
        });
        (std::mem::take(&mut asks.permissions), questions)
    };
    let session = &place.slot.id;
    for (request, _) in permissions {
        let id = request.id;
        shared.publish_event(session, AgentEvent::PermissionCancelled { id });
    }
    for id in questions {
        shared.publish_event(session, AgentEvent::QuestionsCancelled { id });
    }
}

/// What a child that ended without a word is told, once. Some CLIs end the turn as soon as a
/// command is refused.
fn asked_again(only_reads: bool) -> Prompt {
    let how = if only_reads {
        " Only commands are refused in this task: reading files with your own tools is allowed and \
         is not a way around it. Go on that way, without commands or subagents."
    } else {
        ""
    };
    format!(
        "You ended without a result, so whoever gave you the task got nothing.{how} Finish the \
         task and write the result. If you cannot, write why."
    )
    .as_str()
    .into()
}

/// Talks to a child until it has nothing left to do, collecting what it writes.
async fn converse(
    shared: &Shared,
    task: &NewTask,
    place: &mut Place,
    handle: &dyn SessionHandle,
    mut events: mpsc::Receiver<AgentEvent>,
    prompt: &Prompt,
    measured: &mut Measured,
) -> Result<()> {
    handle.send(prompt).await?;
    let mut insisted = false;
    let child = Arc::clone(&place.child);
    let session = place.slot.id.clone();
    let mut allowed = HashSet::new();
    let mut working = true;
    let mut follows = false;
    // An answer sent as a message during a turn may arrive just as the turn ends.
    let mut unread = false;
    let mut kept_until = None;
    loop {
        let deadline = {
            let asks = child.asks();
            // One that asked without a pause still waits for the answer after its turn.
            let waits = !asks.questions.is_empty() || !place.replies.is_empty();
            let ended =
                !working && !waits && kept_until.is_none_or(|until| until <= Instant::now());
            if ended {
                None
            } else {
                if working && !asks.is_blocking() {
                    measured.go_on();
                } else {
                    measured.pause();
                }
                Some(asks.next_deadline().into_iter().chain(kept_until).min())
            }
        };
        let Some(deadline) = deadline else {
            if !child.answer().text().trim().is_empty() {
                return Ok(());
            }
            if insisted {
                // What it changed counts, but one that only reads has nothing else to give.
                return if task.changes_files {
                    Ok(())
                } else {
                    Err(Error::NoResult)
                };
            }
            insisted = true;
            working = true;
            kept_until = None;
            handle.send(&asked_again(!task.changes_files)).await?;
            continue;
        };
        let event = tokio::select! {
            // What the agent already did comes before what it is sent.
            biased;
            event = events.recv() => event.ok_or(kira_core::Error::SessionClosed)?,
            Some(reply) = place.replies.recv() => {
                if pass_on(&child, handle, reply, &mut allowed).await? {
                    unread = working;
                    working = true;
                }
                continue;
            }
            () = sleep_until(deadline.unwrap_or_else(Instant::now).into()), if deadline.is_some() => {
                // Otherwise its time in the past would wake this up again and again.
                kept_until = kept_until.filter(|until| *until > Instant::now());
                expire(shared, &session, &child, handle).await?;
                shared.show_state(&place.slot).await?;
                continue;
            }
        };
        if is_work(&event) {
            working = true;
            kept_until = None;
        }
        match event {
            AgentEvent::TextDelta { text } => {
                child.answer().push(&text);
            }
            AgentEvent::Message { message } if message.role == Role::Assistant => {
                child.answer().complete(&message.text);
            }
            AgentEvent::PermissionRequested { mut request } => {
                if allowed.contains(&request.tool) {
                    let allow = PermissionDecision::Allow;
                    handle.respond(&request.id, allow).await?;
                    continue;
                }
                request.id = PermissionId::new(child.shown_id(request.id.as_str()));
                request.subagent = Some(child.subagent_id());
                let deadline = Instant::now() + shared.approval_timeout;
                child.asks().permissions.push((request.clone(), deadline));
                shared.show_state(&place.slot).await?;
                shared.publish_event(&session, AgentEvent::PermissionRequested { request });
            }
            AgentEvent::PermissionCancelled { id } => {
                let id = PermissionId::new(child.shown_id(id.as_str()));
                let withdrawn = child.asks().take_permission(&id);
                if withdrawn.is_some() {
                    shared.show_state(&place.slot).await?;
                    shared.publish_event(&session, AgentEvent::PermissionCancelled { id });
                }
            }
            AgentEvent::QuestionsAsked { mut request } => {
                request.id = QuestionId::new(child.shown_id(request.id.as_str()));
                request.subagent = Some(child.subagent_id());
                let deadline = Instant::now() + shared.approval_timeout;
                child.asks().questions.push((request.clone(), deadline));
                shared.show_state(&place.slot).await?;
                shared.publish_event(&session, AgentEvent::QuestionsAsked { request });
            }
            AgentEvent::QuestionsCancelled { id } => {
                let id = QuestionId::new(child.shown_id(id.as_str()));
                let withdrawn = child.asks().take_question(&id);
                if withdrawn.is_some() {
                    shared.show_state(&place.slot).await?;
                    shared.publish_event(&session, AgentEvent::QuestionsCancelled { id });
                }
            }
            AgentEvent::Usage { usage, .. } => measured.add(usage),
            AgentEvent::Limits { limits } => {
                shared
                    .storage
                    .save_usage_limits(child.agent.clone(), limits.clone())
                    .await?;
                shared.publish_event(&session, AgentEvent::Limits { limits });
            }
            AgentEvent::PromptsRead { .. } => unread = false,
            AgentEvent::TurnFollows => follows = true,
            AgentEvent::TurnCompleted => {
                working = std::mem::take(&mut follows);
                if std::mem::take(&mut unread) && !working {
                    kept_until = Some(Instant::now() + NEXT_TURN);
                }
                cancel_asks(shared, place, false);
                shared.show_state(&place.slot).await?;
            }
            AgentEvent::Failed { message } => return Err(Error::Guest(message)),
            _ => {}
        }
    }
}

/// Gives a child what the user answered. Returns whether it starts to work with it.
async fn pass_on(
    child: &Child,
    handle: &dyn SessionHandle,
    reply: Reply,
    allowed: &mut HashSet<String>,
) -> Result<bool> {
    match reply {
        Reply::Permission(request, decision) => {
            let id = PermissionId::new(child.own_id(request.id.as_str()));
            // For this child only: what another agent calls the same may be something else.
            let decision = if decision == PermissionDecision::AllowAlways {
                allowed.insert(request.tool);
                PermissionDecision::Allow
            } else {
                decision
            };
            handle.respond(&id, decision).await?;
            Ok(false)
        }
        Reply::Questions(request, reply) if request.blocking => {
            let id = QuestionId::new(child.own_id(request.id.as_str()));
            handle.answer(&id, &reply).await?;
            Ok(false)
        }
        Reply::Questions(request, reply) => {
            let Some(text) = reply.as_message(&request.questions) else {
                return Ok(false);
            };
            let mut prompt = Prompt::from(text.as_str());
            // Any id makes the driver say when the agent reads it.
            prompt.id = Some(1);
            handle.send(&prompt).await?;
            Ok(true)
        }
    }
}

/// Denies the requests and declines the questions of a child that nobody answered in time.
async fn expire(
    shared: &Shared,
    session: &SessionId,
    child: &Child,
    handle: &dyn SessionHandle,
) -> Result<()> {
    let now = Instant::now();
    let (permissions, questions) = {
        let mut asks = child.asks();
        let permissions: Vec<_> = asks
            .permissions
            .extract_if(.., |(_, at)| *at <= now)
            .collect();
        let questions: Vec<_> = asks
            .questions
            .extract_if(.., |(_, at)| *at <= now)
            .collect();
        (permissions, questions)
    };
    for (PermissionRequest { id, .. }, _) in permissions {
        let own = PermissionId::new(child.own_id(id.as_str()));
        shared.publish_event(session, AgentEvent::PermissionCancelled { id });
        handle.respond(&own, PermissionDecision::Deny).await?;
    }
    for (QuestionRequest { id, blocking, .. }, _) in questions {
        let own = QuestionId::new(child.own_id(id.as_str()));
        shared.publish_event(session, AgentEvent::QuestionsCancelled { id });
        if blocking {
            handle.answer(&own, &QuestionReply::Declined).await?;
        }
    }
    Ok(())
}

/// The state the children of a session give it. `None` without children.
pub(crate) fn state_of(children: &[Arc<Child>]) -> Option<SessionState> {
    if children.is_empty() {
        return None;
    }
    let waits = children.iter().any(|child| child.asks().is_blocking());
    Some(if waits {
        SessionState::Waiting
    } else {
        SessionState::Working
    })
}
