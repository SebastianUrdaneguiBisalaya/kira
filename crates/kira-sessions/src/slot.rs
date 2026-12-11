//! In-memory side of one session: its running agent and what it is doing.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use kira_core::{AgentEvent, SessionHandle, SessionId, SessionState, Subagent};
use kira_storage::{ProjectId, SessionRecord};
use tokio::sync::mpsc;

use crate::{Change, Result, RunningSubagent, Shared};

pub(crate) struct Slot {
    pub(crate) id: SessionId,
    pub(crate) project_id: ProjectId,
    /// `None` while no agent is running.
    pub(crate) connection: tokio::sync::Mutex<Option<Connection>>,
    activity: Mutex<Activity>,
    /// Tells apart the current connection from earlier ones.
    generation: AtomicU64,
}

pub(crate) struct Connection {
    pub(crate) handle: Arc<dyn SessionHandle>,
    pub(crate) generation: u64,
}

pub(crate) struct Activity {
    pub(crate) state: SessionState,
    pub(crate) subagents: Vec<(Subagent, Instant)>,
}

impl Slot {
    pub(crate) fn new(record: &SessionRecord) -> Self {
        Self {
            id: record.id.clone(),
            project_id: record.project_id.clone(),
            connection: tokio::sync::Mutex::new(None),
            activity: Mutex::new(Activity {
                state: SessionState::Done,
                subagents: Vec::new(),
            }),
            generation: AtomicU64::new(0),
        }
    }

    pub(crate) fn activity(&self) -> MutexGuard<'_, Activity> {
        self.activity.lock().unwrap_or_else(PoisonError::into_inner)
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
    while let Some(event) = events.recv().await {
        if !slot.is_current(generation) {
            return;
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
        shared.publish(&slot.id, Change::Event { event });
    }

    // The agent exited by itself: forget it, so the next message resumes.
    let mut connection = slot.connection.lock().await;
    if connection
        .as_ref()
        .is_some_and(|open| open.generation == generation)
    {
        *connection = None;
        slot.activity().subagents.clear();
        // Nobody to report a failure to; storage settles states on restart.
        let _ = shared.set_state(&slot, SessionState::Done).await;
    }
}

async fn apply(shared: &Shared, slot: &Slot, event: &AgentEvent) -> Result<()> {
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
        AgentEvent::TurnCompleted | AgentEvent::Failed { .. } => {
            shared.set_state(slot, SessionState::Done).await?;
        }
        _ => {}
    }
    Ok(())
}
