//! Messages sent to the agent that it has not finished answering.
//!
//! The CLI answers each message when its turn ends. One sent during a turn joins it: the CLI
//! answers the earlier message right away and goes on with the new one. So the agent works while
//! any message is unanswered. Other CLIs have a method of their own for a message that joins a turn,
//! which has no answer when the turn ends.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

struct Sent {
    /// The request that carries it.
    request: u64,
    /// Kira's id of the message.
    prompt: Option<i64>,
    read: bool,
}

#[derive(Default)]
struct Messages {
    unanswered: Vec<Sent>,
    /// Kira's ids of the ones the CLI added to the turn in progress, until the agent goes on.
    joined: Vec<i64>,
}

/// Shared by who sends and who reads the answers.
#[derive(Clone, Default)]
pub(crate) struct Turns(Arc<Mutex<Messages>>);

impl Turns {
    fn lock(&self) -> MutexGuard<'_, Messages> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes a message, before it is sent so that its answer cannot come first.
    pub(crate) fn sent(&self, request: u64, prompt: Option<i64>) {
        self.lock().unanswered.push(Sent {
            request,
            prompt,
            read: false,
        });
    }

    /// Forgets a message, because it was answered or could not be sent.
    pub(crate) fn remove(&self, request: u64) {
        let mut messages = self.lock();
        messages.unanswered.retain(|sent| sent.request != request);
    }

    /// Whether this request carries a message that is unanswered.
    pub(crate) fn has(&self, request: u64) -> bool {
        let messages = self.lock();
        messages
            .unanswered
            .iter()
            .any(|sent| sent.request == request)
    }

    /// The agent did something, so it has read the oldest message. Returns whether that is news
    /// and its id.
    pub(crate) fn read_oldest(&self) -> Option<Option<i64>> {
        let mut messages = self.lock();
        let oldest = messages.unanswered.first_mut().filter(|sent| !sent.read)?;
        oldest.read = true;
        Some(oldest.prompt)
    }

    /// Like [`read_oldest`](Self::read_oldest), for the message of this request.
    pub(crate) fn read(&self, request: u64) -> Option<Option<i64>> {
        let mut messages = self.lock();
        let found = messages
            .unanswered
            .iter_mut()
            .find(|sent| sent.request == request && !sent.read)?;
        found.read = true;
        Some(found.prompt)
    }

    /// Whether every message was answered.
    pub(crate) fn is_idle(&self) -> bool {
        self.lock().unanswered.is_empty()
    }

    /// Notes a message that the CLI added to the turn in progress.
    pub(crate) fn joined(&self, prompt: Option<i64>) {
        self.lock().joined.extend(prompt);
    }

    /// The messages added to the turn since the last time, which the agent has read by now.
    pub(crate) fn take_joined(&self) -> Vec<i64> {
        std::mem::take(&mut self.lock().joined)
    }
}
