//! Guests: another provider's agent that reviews the changes of a session.
//!
//! A guest runs next to the session's own agent, reads the same folder in plan
//! mode and ends with its answer. Agents share no memory, so it is given the
//! latest messages of the chat.

use std::{
    fmt::Write,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use kira_core::{
    AgentDriver, AgentEvent, Effort, PermissionDecision, PermissionMode, Prompt, ProviderId,
    QuestionReply, Role, SessionConfig, SessionHandle, SessionId, Usage,
};
use kira_storage::{AgentModel, SessionRecord, StoredMessage, Turn, TurnResult};
use tokio::sync::watch;

use crate::{Change, Error, Result, SessionManager, Shared};

/// Messages of the chat given to a guest.
const CONTEXT_MESSAGES: u32 = 12;
/// Characters given of each of them.
const CONTEXT_CHARS: usize = 4_000;
/// Bytes after which the rest of an answer is dropped, so memory stays bounded.
const MAX_ANSWER: usize = 1024 * 1024;

/// A guest that was given its place in the registry.
pub(crate) struct Entered {
    pub(crate) guest: Arc<Guest>,
    /// Where it has its place, to be given back when it ends.
    pub(crate) session: SessionId,
    stopped: watch::Receiver<bool>,
    /// Tells that it ended by being dropped.
    _ending: watch::Sender<()>,
}

/// A guest that is working.
pub(crate) struct Guest {
    agent: ProviderId,
    answer: Mutex<Answer>,
    /// Set to ask it to stop.
    stop: watch::Sender<bool>,
    /// Closes once its process is gone and its answer is saved.
    ended: watch::Receiver<()>,
}

impl Guest {
    fn answer(&self) -> MutexGuard<'_, Answer> {
        self.answer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What it wrote, leaving nothing behind.
    pub(crate) fn take_answer(&self) -> String {
        std::mem::take(&mut self.answer().text)
    }

    /// Stops it and waits until nothing of it is left running.
    pub(crate) async fn stop(&self) {
        self.stop.send_replace(true);
        let mut ended = self.ended.clone();
        // Nothing is ever sent: it fails when the guest drops its end.
        while ended.changed().await.is_ok() {}
    }
}

/// What a guest wrote so far: its messages, one paragraph after another.
#[derive(Default)]
pub(crate) struct Answer {
    text: String,
    /// Where the message being written starts; `None` between messages.
    open: Option<usize>,
}

impl Answer {
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// Adds a piece of a message.
    pub(crate) fn push(&mut self, piece: &str) {
        if self.text.len() + piece.len() > MAX_ANSWER {
            return;
        }
        if self.open.is_none() {
            if !self.text.is_empty() {
                self.text.push_str("\n\n");
            }
            self.open = Some(self.text.len());
        }
        self.text.push_str(piece);
    }

    /// Ends the message being written with its whole text.
    pub(crate) fn complete(&mut self, message: &str) {
        match self.open {
            Some(start) if start + message.len() <= MAX_ANSWER => {
                self.text.truncate(start);
                self.text.push_str(message);
            }
            Some(_) => {}
            None => self.push(message),
        }
        self.open = None;
    }
}

impl SessionManager {
    /// The driver of a guest for this session.
    pub(crate) fn guest_driver(
        &self,
        record: &SessionRecord,
        agent: &ProviderId,
        effort: Option<Effort>,
    ) -> Result<Arc<dyn AgentDriver>> {
        if agent == &record.provider {
            return Err(Error::OwnAgent);
        }
        let driver = Arc::clone(self.driver(agent)?);
        let capabilities = driver.capabilities();
        if !capabilities
            .permission_modes
            .contains(&PermissionMode::Plan)
        {
            return Err(kira_core::Error::UnsupportedPermissionMode(PermissionMode::Plan).into());
        }
        if effort.is_some_and(|effort| !capabilities.efforts.contains(&effort)) {
            return Err(kira_core::Error::UnsupportedEffort.into());
        }
        Ok(driver)
    }

    /// Takes the place of a guest, so there is one per session, and quitting
    /// finds it.
    pub(crate) fn enter(&self, id: &SessionId, agent: &ProviderId) -> Result<Entered> {
        let (stop, stopped) = watch::channel(false);
        let (ending, ended) = watch::channel(());
        let guest = Arc::new(Guest {
            agent: agent.clone(),
            answer: Mutex::default(),
            stop,
            ended,
        });
        let mut registry = self.shared.registry();
        if registry.shutting_down {
            return Err(Error::ShuttingDown);
        }
        if registry.guests.contains_key(id) {
            return Err(Error::Busy);
        }
        registry.guests.insert(id.clone(), Arc::clone(&guest));
        Ok(Entered {
            guest,
            session: id.clone(),
            stopped,
            _ending: ending,
        })
    }

    /// Stops the guest of a session, if there is one.
    pub(crate) async fn stop_guest(&self, id: &SessionId) {
        let guest = self.shared.registry().guests.get(id).cloned();
        if let Some(guest) = guest {
            guest.stop().await;
        }
    }
}

/// What a guest of this session is told to answer `question`.
pub(crate) async fn briefing_for(
    manager: &SessionManager,
    record: &SessionRecord,
    question: &str,
) -> Result<String> {
    let storage = &manager.shared.storage;
    let latest = storage
        .messages(record.id.clone(), None, CONTEXT_MESSAGES)
        .await?;
    let name = |agent: &ProviderId| {
        manager
            .driver(agent)
            .map_or_else(|_| agent.as_str().to_owned(), |driver| driver.name())
    };
    Ok(briefing(
        &name(&record.provider),
        &latest.items,
        name,
        question,
    ))
}

/// What a guest is told: its role, the latest messages and the question.
fn briefing(
    own: &str,
    latest: &[StoredMessage],
    name: impl Fn(&ProviderId) -> String,
    question: &str,
) -> String {
    let mut text = format!(
        "You are a guest in a conversation between a user and {own}, another coding agent \
         that works in this folder. Answer the user's message. Only read: do not change files \
         or anything else.\n\n"
    );
    if !latest.is_empty() {
        text.push_str("<latest_messages>\n");
        for StoredMessage { message, agent, .. } in latest {
            let agent = agent.as_ref().map_or_else(|| own.to_owned(), &name);
            let shown = match message.text.char_indices().nth(CONTEXT_CHARS) {
                Some((end, _)) => format!("{} […]", &message.text[..end]),
                None => message.text.clone(),
            };
            // Writing to a string cannot fail.
            let _ = match message.role {
                Role::User => write!(text, "[user to {agent}]\n{shown}\n\n"),
                Role::Assistant => write!(text, "[{agent}]\n{shown}\n\n"),
            };
        }
        text.push_str("</latest_messages>\n\n");
    }
    text.push_str("The user's message for you:\n\n");
    text.push_str(question);
    text
}

/// Runs a guest from start to end, leaving no process. Returns whether it
/// ended its turn, and not because it was stopped.
pub(crate) async fn run(
    shared: &Shared,
    entered: &Entered,
    driver: &dyn AgentDriver,
    record: &SessionRecord,
    chosen: AgentModel,
    prompt: &Prompt,
) -> Result<bool> {
    let config = SessionConfig {
        working_dir: record.working_dir.clone(),
        model: chosen.model.clone(),
        permission_mode: PermissionMode::Plan,
        effort: chosen.effort,
        spent_usd: 0.0,
        tools: None,
    };
    let mut stopped = entered.stopped.clone();
    let mut handle = None;
    let mut usage = Usage::default();
    let started = Instant::now();
    let outcome = tokio::select! {
        () = async { let _ = stopped.wait_for(|stop| *stop).await; } => Ok(false),
        ended = converse(shared, entered, driver, config, prompt, &mut handle, &mut usage) => {
            ended.map(|()| true)
        }
    };
    // One that never started did nothing.
    if handle.is_some() {
        let turn = Turn {
            provider: entered.guest.agent.clone(),
            model: chosen.model,
            usage,
            duration: Some(started.elapsed()),
            result: Some(match outcome {
                Ok(true) => TurnResult::Completed,
                Ok(false) => TurnResult::Stopped,
                Err(_) => TurnResult::Failed,
            }),
        };
        // The statistics must not cost the user the answer.
        let _ = shared.storage.record_turn(record.id.clone(), turn).await;
    }
    let closed = match handle {
        Some(handle) => handle.stop().await,
        // Dropping a start halfway ends its process.
        None => Ok(()),
    };
    let completed = outcome?;
    closed?;
    Ok(completed)
}

/// Talks to the guest until its turn ends, collecting what it writes.
async fn converse(
    shared: &Shared,
    entered: &Entered,
    driver: &dyn AgentDriver,
    config: SessionConfig,
    prompt: &Prompt,
    handle: &mut Option<Box<dyn SessionHandle>>,
    usage: &mut Usage,
) -> Result<()> {
    let guest = &entered.guest;
    let session = driver.start(config).await?;
    let mut events = session.events;
    // Left with the caller, who stops it however this ends.
    let handle = handle.insert(session.handle);
    handle.send(prompt).await?;

    let mut follows = false;
    while let Some(event) = events.recv().await {
        match event {
            AgentEvent::TextDelta { text } => {
                guest.answer().push(&text);
            }
            AgentEvent::Message { message } if message.role == Role::Assistant => {
                guest.answer().complete(&message.text);
            }
            // It only reads, so whatever needs approval is refused.
            AgentEvent::PermissionRequested { request } => {
                handle
                    .respond(&request.id, PermissionDecision::Deny)
                    .await?;
            }
            // Nobody sees them. Without a pause there is nothing to reply to.
            AgentEvent::QuestionsAsked { request } if request.blocking => {
                handle.answer(&request.id, &QuestionReply::Declined).await?;
            }
            AgentEvent::Usage { usage: spent, .. } => usage.add(spent),
            AgentEvent::Limits { limits } => {
                shared
                    .storage
                    .save_usage_limits(guest.agent.clone(), limits.clone())
                    .await?;
                let event = AgentEvent::Limits { limits };
                shared.publish(&entered.session, Change::Event { event });
            }
            AgentEvent::TurnFollows => follows = true,
            AgentEvent::TurnCompleted if follows => follows = false,
            AgentEvent::TurnCompleted => return Ok(()),
            AgentEvent::Failed { message } => return Err(Error::Guest(message)),
            _ => {}
        }
    }
    Err(kira_core::Error::SessionClosed.into())
}

#[cfg(test)]
mod tests {
    use kira_core::Message;

    use super::*;

    #[test]
    fn joins_the_messages_of_an_answer() {
        let mut answer = Answer::default();
        answer.push("Let me ");
        answer.push("look");
        // The whole message is the one that counts.
        answer.complete("Let me look.");
        answer.complete("Done.");
        assert_eq!(answer.text, "Let me look.\n\nDone.");
    }

    #[test]
    fn briefs_the_guest_with_a_bounded_part_of_the_chat() {
        let message = |role, text: String, agent: Option<&str>| StoredMessage {
            id: 1,
            message: Message { role, text },
            agent: agent.map(ProviderId::new),
            not_started: Vec::new(),
            created_at: 0,
        };
        let latest = [
            message(Role::User, "ñ".repeat(CONTEXT_CHARS + 1), None),
            message(Role::Assistant, "ok".into(), None),
            message(Role::Assistant, "hm".into(), Some("two")),
        ];

        let text = briefing(
            "One",
            &latest,
            |agent| agent.as_str().to_uppercase(),
            "Why?",
        );

        assert!(text.contains(&format!(
            "[user to One]\n{} […]\n",
            "ñ".repeat(CONTEXT_CHARS)
        )));
        assert!(text.contains("[One]\nok\n"));
        assert!(text.contains("[TWO]\nhm\n"));
        assert!(text.ends_with("Why?"));
    }
}
