//! Messages sent to the agent that it has not finished answering.
//!
//! The CLI answers each message when its turn ends. One sent during a turn joins it: the CLI
//! answers the earlier message right away and goes on with the new one. So the agent works while
//! any message is unanswered.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

struct Sent {
    /// The request that carries it.
    request: u64,
    /// Kira's id of the message.
    prompt: Option<i64>,
    read: bool,
}

/// Shared by who sends and who reads the answers.
#[derive(Clone, Default)]
pub(crate) struct Turns(Arc<Mutex<Vec<Sent>>>);

impl Turns {
    fn lock(&self) -> MutexGuard<'_, Vec<Sent>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes a message, before it is sent so that its answer cannot come first.
    pub(crate) fn sent(&self, request: u64, prompt: Option<i64>) {
        self.lock().push(Sent {
            request,
            prompt,
            read: false,
        });
    }

    /// Forgets a message, because it was answered or could not be sent.
    pub(crate) fn remove(&self, request: u64) {
        self.lock().retain(|sent| sent.request != request);
    }

    /// Whether this request carries a message that is unanswered.
    pub(crate) fn has(&self, request: u64) -> bool {
        self.lock().iter().any(|sent| sent.request == request)
    }

    /// The agent did something, so it has read the oldest message. Returns whether that is news
    /// and its id.
    pub(crate) fn read_oldest(&self) -> Option<Option<i64>> {
        let mut sent = self.lock();
        let oldest = sent.first_mut().filter(|sent| !sent.read)?;
        oldest.read = true;
        Some(oldest.prompt)
    }

    /// Like [`read_oldest`](Self::read_oldest), for the message of this request.
    pub(crate) fn read(&self, request: u64) -> Option<Option<i64>> {
        let mut sent = self.lock();
        let found = sent
            .iter_mut()
            .find(|sent| sent.request == request && !sent.read)?;
        found.read = true;
        Some(found.prompt)
    }

    /// Whether every message was answered.
    pub(crate) fn is_idle(&self) -> bool {
        self.lock().is_empty()
    }
}
