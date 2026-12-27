//! In-memory side of one session: its running agent and what it is doing.

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use kira_core::{
    AgentEvent, ExtensionUse, PermissionDecision, PermissionId, PermissionRequest, ProviderId,
    QuestionId, QuestionRequest, SessionHandle, SessionId, SessionState, Subagent, SubagentId,
    ToolKind, Usage,
};
use kira_mcp::Access;
use kira_storage::{MAX_EXTENSIONS, ProjectId, SessionRecord, Turn, TurnExtensions, TurnResult};
use tokio::{sync::mpsc, time::sleep_until};

use crate::{
    Change, Result, RunningSubagent, Shared, branch,
    child::{self, Stop},
    deny_expired, mentions, tasks,
};

pub(crate) struct Slot {
    pub(crate) id: SessionId,
    pub(crate) project_id: ProjectId,
    /// The session's own agent, which never changes.
    provider: ProviderId,
    pub(crate) working_dir: PathBuf,
    /// `None` while no agent is running.
    pub(crate) connection: tokio::sync::Mutex<Option<Connection>>,
    activity: Mutex<Activity>,
    /// Tools the user allowed for the rest of the session. Kept when the agent restarts, and
    /// forgotten when Kira quits.
    always_allowed: Mutex<HashSet<String>>,
    /// Tells apart the current connection from earlier ones.
    generation: AtomicU64,
    /// The state the user sees, held while it changes. It is not only the agent's own: a session
    /// works while its children do.
    pub(crate) shown: tokio::sync::Mutex<SessionState>,
    /// Tokens in the context at the agent's latest request; 0 until it makes one.
    context: AtomicU64,
}

pub(crate) struct Connection {
    pub(crate) handle: Arc<dyn SessionHandle>,
    pub(crate) generation: u64,
    /// The agent's token for Kira's tools, which stops working with the connection.
    pub(crate) _tools: Option<Access>,
}

pub(crate) struct Activity {
    state: SessionState,
    /// The turn in progress as the statistics count it.
    measured: Option<Measured>,
    pub(crate) subagents: Vec<(Subagent, Instant)>,
    /// Requests waiting for the user, each with when it expires.
    permissions: Vec<(PermissionRequest, Instant)>,
    /// Questions waiting for the user. Those that pause the agent expire, and end with the turn
    /// or the agent. The others have no deadline: they can still be answered later.
    questions: Vec<(QuestionRequest, Option<Instant>)>,
    /// The turn in progress, if Kira sent its message.
    turn: Option<TurnExtensions>,
    /// Messages sent during a turn that the agent has not read yet, oldest first. At most
    /// [`MAX_QUEUED`].
    queued: Vec<i64>,
    /// The agent said it starts another turn by itself when this one ends.
    turn_follows: bool,
    /// Agents mentioned in messages that were given no task yet, by message.
    mentions: Vec<(i64, Vec<ProviderId>)>,
}

/// What a turn has taken so far.
#[derive(Default)]
pub(crate) struct Measured {
    usage: Usage,
    /// Time worked before `since`.
    worked: Duration,
    /// When it last started or went on; `None` while it is paused for the user.
    since: Option<Instant>,
}

impl Measured {
    pub(crate) fn go_on(&mut self) {
        self.since.get_or_insert_with(Instant::now);
    }

    pub(crate) fn add(&mut self, usage: Usage) {
        self.usage.add(usage);
    }

    /// What it spent and how long it worked.
    pub(crate) fn finish(mut self) -> (Usage, Duration) {
        self.pause();
        (self.usage, self.worked)
    }

    pub(crate) fn pause(&mut self) {
        if let Some(since) = self.since.take() {
            self.worked += since.elapsed();
        }
    }
}

/// Messages that can wait for the agent at once.
pub(crate) const MAX_QUEUED: usize = 32;

/// How a turn ended.
struct TurnEnd {
    /// What it used, if anything.
    uses: Option<TurnExtensions>,
    /// Messages that were waiting and that no turn is known to follow for.
    left: Vec<i64>,
    /// Another turn starts by itself.
    follows: bool,
}

impl Activity {
    /// Moves to a state, counting only the time the agent works.
    fn enter(&mut self, state: SessionState) {
        self.state = state;
        match state {
            SessionState::Working => self.measured.get_or_insert_default().go_on(),
            SessionState::Waiting => {
                if self.is_blocked()
                    && let Some(measured) = &mut self.measured
                {
                    measured.pause();
                }
            }
            // A turn that ended was taken before. One still here never reached the agent.
            SessionState::Done => self.measured = None,
        }
    }

    /// Something pauses the agent until the user answers.
    fn is_blocked(&self) -> bool {
        !self.permissions.is_empty() || self.questions.iter().any(|(request, _)| request.blocking)
    }

    /// Forgets the requests the agent was paused for.
    fn clear_blocking(&mut self) {
        self.permissions.clear();
        self.questions.retain(|(request, _)| !request.blocking);
    }

    /// Starts counting what the turn of `message_id` uses. Returns what the one before it used.
    fn begin_turn(&mut self, message_id: i64) -> Option<TurnExtensions> {
        let ended = self.finish_turn();
        self.turn = Some(TurnExtensions {
            message_id,
            uses: Vec::new(),
        });
        ended
    }

    /// What the finished turn used, if it used anything.
    fn finish_turn(&mut self) -> Option<TurnExtensions> {
        let mut turn = self.turn.take()?;
        if turn.uses.is_empty() {
            return None;
        }
        // Stable, so ties keep the order they were first used in.
        turn.uses.sort_by_key(|used| std::cmp::Reverse(used.count));
        Some(turn)
    }
}

impl Slot {
    pub(crate) fn new(record: &SessionRecord) -> Self {
        Self {
            id: record.id.clone(),
            project_id: record.project_id.clone(),
            provider: record.provider.clone(),
            working_dir: record.working_dir.clone(),
            connection: tokio::sync::Mutex::new(None),
            activity: Mutex::new(Activity {
                state: SessionState::Done,
                measured: None,
                subagents: Vec::new(),
                permissions: Vec::new(),
                questions: Vec::new(),
                turn: None,
                queued: Vec::new(),
                turn_follows: false,
                mentions: Vec::new(),
            }),
            always_allowed: Mutex::new(HashSet::new()),
            generation: AtomicU64::new(0),
            shown: tokio::sync::Mutex::new(SessionState::Done),
            context: AtomicU64::new(0),
        }
    }

    /// Remembers how many tokens the context holds now.
    pub(crate) fn set_context(&self, tokens: u64) {
        self.context.store(tokens, Ordering::Relaxed);
    }

    /// The context at the turn's last request, if the agent reported one.
    pub(crate) fn context(&self) -> Option<u64> {
        Some(self.context.load(Ordering::Relaxed)).filter(|tokens| *tokens > 0)
    }

    pub(crate) fn activity(&self) -> MutexGuard<'_, Activity> {
        self.activity.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn enter(&self, state: SessionState) {
        self.activity().enter(state);
    }

    fn add_usage(&self, usage: Usage) {
        let mut activity = self.activity();
        activity.measured.get_or_insert_default().usage.add(usage);
    }

    /// Takes the turn in progress, so that it is recorded once however it ends.
    fn take_measured(&self) -> Option<Measured> {
        let mut measured = self.activity().measured.take()?;
        measured.pause();
        Some(measured)
    }

    /// The state of the session's own agent.
    pub(crate) fn state(&self) -> SessionState {
        self.activity().state
    }

    pub(crate) fn is_active(&self) -> bool {
        self.activity().state != SessionState::Done
    }

    pub(crate) fn next_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    /// The running agent, if any.
    pub(crate) async fn handle(&self) -> Option<Arc<dyn SessionHandle>> {
        let connection = self.connection.lock().await;
        connection.as_ref().map(|open| Arc::clone(&open.handle))
    }

    /// Forgets everything that belonged to a connection that ended. Returns
    /// the messages the agent never read. Questions it was not paused for stay:
    /// their answers are a message, which resumes it.
    pub(crate) fn clear_activity(&self) -> Vec<i64> {
        let mut activity = self.activity();
        activity.subagents.clear();
        activity.clear_blocking();
        activity.turn = None;
        activity.turn_follows = false;
        activity.mentions.clear();
        std::mem::take(&mut activity.queued)
    }

    /// Takes in a message about to be sent. Between turns it starts one, and
    /// the session counts as working from here on; during a turn it waits.
    /// Returns whether it waits.
    pub(crate) fn accept(&self, message_id: i64) -> bool {
        let mut activity = self.activity();
        if activity.state == SessionState::Done {
            activity.enter(SessionState::Working);
            activity.begin_turn(message_id);
            return false;
        }
        activity.queued.push(message_id);
        true
    }

    /// Forgets a waiting message that could not be sent.
    pub(crate) fn unqueue(&self, message_id: i64) {
        self.activity().queued.retain(|id| *id != message_id);
    }

    /// Waits for these agents, mentioned in a message, to be given a task.
    pub(crate) fn mention(&self, message_id: i64, agents: Vec<ProviderId>) {
        self.activity().mentions.push((message_id, agents));
    }

    /// Forgets the mentions of a message that could not be sent.
    pub(crate) fn forget_mentions(&self, message_id: i64) {
        self.activity().mentions.retain(|(id, _)| *id != message_id);
    }

    /// This agent was given a task.
    pub(crate) fn was_started(&self, agent: &ProviderId) {
        let mut activity = self.activity();
        for (_, agents) in &mut activity.mentions {
            agents.retain(|mentioned| mentioned != agent);
        }
        activity.mentions.retain(|(_, agents)| !agents.is_empty());
    }

    /// The mentioned agents that were given no task, by message. They are not waited for anymore.
    pub(crate) fn take_mentions(&self) -> Vec<(i64, Vec<ProviderId>)> {
        std::mem::take(&mut self.activity().mentions)
    }

    /// Messages the agent has not read yet, oldest first.
    pub(crate) fn queued(&self) -> Vec<i64> {
        self.activity().queued.clone()
    }

    /// The agent read these messages. What it does from now on belongs to the
    /// latest of them; returns what it had used for the one before.
    fn read(&self, ids: &[i64]) -> Option<TurnExtensions> {
        let mut activity = self.activity();
        let waiting = activity.queued.len();
        activity.queued.retain(|id| !ids.contains(id));
        // The agent repeats the messages of the turn in progress.
        if activity.queued.len() == waiting && activity.turn.is_some() {
            return None;
        }
        activity.begin_turn(*ids.iter().max()?)
    }

    /// Ends the turn in progress.
    fn end_turn(&self) -> TurnEnd {
        let mut activity = self.activity();
        activity.clear_blocking();
        let follows = std::mem::take(&mut activity.turn_follows);
        TurnEnd {
            uses: activity.finish_turn(),
            left: if follows {
                Vec::new()
            } else {
                std::mem::take(&mut activity.queued)
            },
            follows,
        }
    }

    /// Counts a skill or MCP tool used by the current turn.
    fn count_use(&self, tool: &ToolKind) {
        if *tool == ToolKind::Builtin {
            return;
        }
        let mut activity = self.activity();
        let Some(turn) = activity.turn.as_mut() else {
            return;
        };
        if let Some(used) = turn.uses.iter_mut().find(|used| &used.tool == tool) {
            used.count = used.count.saturating_add(1);
        } else if turn.uses.len() < MAX_EXTENSIONS {
            turn.uses.push(ExtensionUse {
                tool: tool.clone(),
                count: 1,
            });
        }
    }

    pub(crate) fn pending_permissions(&self) -> Vec<PermissionRequest> {
        self.activity()
            .permissions
            .iter()
            .map(|(request, _)| request.clone())
            .collect()
    }

    /// The pending request with this id, if it is still waiting.
    pub(crate) fn pending_permission(&self, id: &PermissionId) -> Option<PermissionRequest> {
        self.activity()
            .permissions
            .iter()
            .find(|(request, _)| &request.id == id)
            .map(|(request, _)| request.clone())
    }

    /// From now on, requests for `tool` are answered with an allow.
    pub(crate) fn allow_always(&self, tool: String) {
        self.always_allowed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(tool);
    }

    pub(crate) fn is_always_allowed(&self, tool: &str) -> bool {
        self.always_allowed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(tool)
    }

    /// Whether a subagent is running in this session.
    pub(crate) fn has_subagent(&self, id: &SubagentId) -> bool {
        self.activity()
            .subagents
            .iter()
            .any(|(subagent, _)| &subagent.id == id)
    }

    /// Removes a pending request. `false` if it was not there.
    pub(crate) fn take_permission(&self, id: &PermissionId) -> bool {
        let mut activity = self.activity();
        let before = activity.permissions.len();
        activity
            .permissions
            .retain(|(request, _)| &request.id != id);
        activity.permissions.len() < before
    }

    pub(crate) fn pending_questions(&self) -> Vec<QuestionRequest> {
        let activity = self.activity();
        let requests = activity.questions.iter().map(|(request, _)| request);
        requests.cloned().collect()
    }

    /// The pending questions with this id, if they are still waiting.
    pub(crate) fn pending_question(&self, id: &QuestionId) -> Option<QuestionRequest> {
        let activity = self.activity();
        let mut requests = activity.questions.iter().map(|(request, _)| request);
        requests.find(|request| &request.id == id).cloned()
    }

    /// Adds questions, which expire at `deadline` if they pause the agent.
    pub(crate) fn add_question(&self, request: QuestionRequest, deadline: Instant) {
        let deadline = request.blocking.then_some(deadline);
        self.activity().questions.push((request, deadline));
    }

    /// Removes pending questions. `false` if they were not there.
    pub(crate) fn take_question(&self, id: &QuestionId) -> bool {
        let mut activity = self.activity();
        let before = activity.questions.len();
        activity.questions.retain(|(request, _)| &request.id != id);
        activity.questions.len() < before
    }

    pub(crate) fn take_expired_questions(&self) -> Vec<QuestionId> {
        let now = Instant::now();
        let mut expired = Vec::new();
        self.activity().questions.retain(|(request, deadline)| {
            let keep = deadline.is_none_or(|deadline| deadline > now);
            if !keep {
                expired.push(request.id.clone());
            }
            keep
        });
        expired
    }

    pub(crate) fn take_expired(&self) -> Vec<PermissionId> {
        let now = Instant::now();
        let mut expired = Vec::new();
        self.activity().permissions.retain(|(request, deadline)| {
            let keep = *deadline > now;
            if !keep {
                expired.push(request.id.clone());
            }
            keep
        });
        expired
    }

    /// Waiting, with nothing left that pauses the agent.
    pub(crate) fn is_unblocked(&self) -> bool {
        let activity = self.activity();
        activity.state == SessionState::Waiting && !activity.is_blocked()
    }

    fn next_deadline(&self) -> Option<Instant> {
        let activity = self.activity();
        let permissions = activity.permissions.iter().map(|(_, deadline)| *deadline);
        let questions = activity
            .questions
            .iter()
            .filter_map(|(_, deadline)| *deadline);
        permissions.chain(questions).min()
    }

    pub(crate) fn running_subagents(&self) -> Vec<RunningSubagent> {
        self.activity()
            .subagents
            .iter()
            .map(|(subagent, started)| RunningSubagent {
                subagent: subagent.clone(),
                elapsed: started.elapsed(),
            })
            .collect()
    }
}

/// Applies an agent's events until its connection ends.
pub(crate) async fn listen(
    shared: Arc<Shared>,
    slot: Arc<Slot>,
    generation: u64,
    mut events: mpsc::Receiver<AgentEvent>,
) {
    loop {
        let deadline = slot.next_deadline();
        let event = tokio::select! {
            event = events.recv() => event,
            () = sleep_until(deadline.unwrap_or_else(Instant::now).into()),
                if deadline.is_some() =>
            {
                deny_expired(&shared, &slot).await;
                continue;
            }
        };
        let Some(event) = event else { break };
        if !slot.is_current(generation) {
            return;
        }
        // The user already said yes to this tool for the session: nobody is asked.
        if answered_by_rule(&slot, &event).await {
            continue;
        }
        if let Err(error) = apply(&shared, &slot, &event).await {
            let message = format!("Could not save the session: {error}");
            shared.publish(
                &slot.id,
                Change::Event {
                    event: AgentEvent::Failed { message },
                },
            );
        }
        // After a tool or a turn the folder may be on another branch.
        let worked = matches!(
            event,
            AgentEvent::ToolFinished { .. } | AgentEvent::TurnCompleted | AgentEvent::Failed { .. }
        );
        shared.publish(&slot.id, Change::Event { event });
        if worked {
            // Only what the lists show: a failure here must not stop the session.
            let _ = branch::refresh(&shared, &slot.working_dir).await;
        }
    }

    // The agent exited by itself: forget it, so the next message resumes.
    let mut connection = slot.connection.lock().await;
    if connection
        .as_ref()
        .is_some_and(|open| open.generation == generation)
    {
        *connection = None;
        let children = shared.detach_children(&slot.id);
        // Released first: setting the state does not need it.
        drop(connection);
        // What it gave to others ends with it.
        child::stop_all(children, Stop::Interrupted).await;
        // An agent that reported why it ended has no turn in progress anymore.
        if slot.is_active() {
            let message = "The agent exited before it finished".to_owned();
            let event = AgentEvent::Failed { message };
            shared.publish(&slot.id, Change::Event { event });
        }
        // Neither is there for the history. A turn cut short did not finish.
        let _ = save_turn(&shared, &slot, TurnResult::Failed).await;
        slot.clear_activity();
        // Nobody to report a failure to; storage settles states on restart.
        let _ = shared.set_state(&slot, SessionState::Done).await;
    }
}

/// Allows a request for a tool that needs no approval or that the user allowed for the session.
/// `true` if it did.
async fn answered_by_rule(slot: &Slot, event: &AgentEvent) -> bool {
    let AgentEvent::PermissionRequested { request } = event else {
        return false;
    };
    if !tasks::needs_no_approval(&request.tool) && !slot.is_always_allowed(&request.tool) {
        return false;
    }
    let Some(handle) = slot.handle().await else {
        return false;
    };
    // If the agent is gone the request is gone with it, so the failure is not reported.
    handle
        .respond(&request.id, PermissionDecision::Allow)
        .await
        .is_ok()
}

/// Adds the turn in progress, if there is one, to the history.
pub(crate) async fn save_turn(shared: &Shared, slot: &Slot, result: TurnResult) -> Result<()> {
    let Some(measured) = slot.take_measured() else {
        return Ok(());
    };
    // The model cannot change during a turn.
    let record = shared.storage.session(slot.id.clone()).await?;
    let turn = Turn {
        provider: record.provider,
        model: record.model,
        usage: measured.usage,
        duration: Some(measured.worked),
        result: Some(result),
    };
    Ok(shared.storage.record_turn(record.id, turn).await?)
}

/// Records and announces what a turn used, if it used anything.
async fn save_uses(shared: &Shared, slot: &Slot, turn: Option<TurnExtensions>) -> Result<()> {
    let Some(turn) = turn else {
        return Ok(());
    };
    // Announced even if saving fails: the turn did use them.
    let saved = shared
        .storage
        .save_extensions(slot.id.clone(), turn.message_id, turn.uses.clone())
        .await;
    shared.publish(&slot.id, Change::Extensions { extensions: turn });
    Ok(saved?)
}

/// Whether the agent does this only while it works on a turn.
pub(crate) fn is_work(event: &AgentEvent) -> bool {
    matches!(
        event,
        AgentEvent::PromptsRead { .. }
            | AgentEvent::TextDelta { .. }
            | AgentEvent::ReasoningDelta { .. }
            | AgentEvent::Reasoning { .. }
            | AgentEvent::Message { .. }
            | AgentEvent::ToolStarted { .. }
    )
}

async fn apply(shared: &Shared, slot: &Slot, event: &AgentEvent) -> Result<()> {
    // A turn can start by itself: a message can reach the agent just as it ends a turn, too late
    // to be counted as waiting.
    if is_work(event) && !slot.is_active() {
        shared.set_state(slot, SessionState::Working).await?;
    }
    match event {
        AgentEvent::Started {
            resume_token: Some(token),
        } => {
            shared
                .storage
                .set_resume_token(slot.id.clone(), token.clone())
                .await?;
        }
        AgentEvent::Message { message } => {
            shared
                .storage
                .append_message(slot.id.clone(), message.clone())
                .await?;
        }
        AgentEvent::Usage {
            usage,
            context_window,
        } => {
            slot.add_usage(*usage);
            shared
                .storage
                .record_usage(slot.id.clone(), *usage, *context_window, slot.context())
                .await?;
        }
        AgentEvent::Limits { limits } => {
            shared
                .storage
                .save_usage_limits(slot.provider.clone(), limits.clone())
                .await?;
        }
        AgentEvent::SubagentStarted { subagent } => {
            slot.activity()
                .subagents
                .push((subagent.clone(), Instant::now()));
        }
        AgentEvent::SubagentFinished { id } => {
            slot.activity()
                .subagents
                .retain(|(subagent, _)| &subagent.id != id);
        }
        AgentEvent::PermissionRequested { request } => {
            let deadline = Instant::now() + shared.approval_timeout;
            slot.activity()
                .permissions
                .push((request.clone(), deadline));
            shared.set_state(slot, SessionState::Waiting).await?;
        }
        AgentEvent::PermissionCancelled { id } => {
            if slot.take_permission(id) && slot.is_unblocked() {
                shared.set_state(slot, SessionState::Working).await?;
            }
        }
        AgentEvent::QuestionsAsked { request } => {
            slot.add_question(request.clone(), Instant::now() + shared.approval_timeout);
            shared.set_state(slot, SessionState::Waiting).await?;
        }
        AgentEvent::QuestionsCancelled { id } => {
            if slot.take_question(id) && slot.is_unblocked() {
                shared.set_state(slot, SessionState::Working).await?;
            }
        }
        AgentEvent::ContextSize { tokens } => slot.set_context(*tokens),
        AgentEvent::PromptsRead { ids } => save_uses(shared, slot, slot.read(ids)).await?,
        AgentEvent::TurnFollows => slot.activity().turn_follows = true,
        AgentEvent::ToolStarted { kind, .. } => slot.count_use(kind),
        AgentEvent::TurnCompleted | AgentEvent::Failed { .. } => {
            let result = match event {
                AgentEvent::TurnCompleted => TurnResult::Completed,
                _ => TurnResult::Failed,
            };
            let recorded = save_turn(shared, slot, result).await;
            let end = slot.end_turn();
            if !end.left.is_empty() {
                // The agent has nothing waiting, so it took them or dropped them.
                let event = AgentEvent::PromptsRead { ids: end.left };
                shared.publish(&slot.id, Change::Event { event });
            }
            let saved = save_uses(shared, slot, end.uses).await;
            let mut told = Ok(());
            if !end.follows {
                told = mentions::report_not_started(shared, slot).await;
                shared.set_state(slot, SessionState::Done).await?;
            } else if slot.activity().state != SessionState::Working {
                shared.set_state(slot, SessionState::Working).await?;
            } else {
                // The next turn starts to count.
                slot.enter(SessionState::Working);
            }
            saved?;
            told?;
            recorded?;
        }
        _ => {}
    }
    Ok(())
}
