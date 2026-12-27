//! What the agent asks before acting, and how Kira answers.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use kira_core::{AgentEvent, PermissionDecision, PermissionId, QuestionId, QuestionReply};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::question::{self, Form};

/// One of the answers the CLI offers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Offer {
    option_id: String,
    kind: String,
}

/// How a request is answered.
enum Shape {
    /// The ids of the answers that allow or refuse it, this time only.
    Permission {
        allow: Option<String>,
        refuse: Option<String>,
    },
    Questions(Form),
}

struct Waiting {
    /// As the CLI numbered it.
    rpc_id: Value,
    shape: Shape,
}

/// The message that answers a request.
pub(crate) fn answer(rpc_id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": rpc_id, "result": result })
}

impl Waiting {
    fn decide(&self, allow: bool) -> Value {
        let result = match &self.shape {
            Shape::Permission {
                allow: yes,
                refuse: no,
            } => match if allow { yes } else { no } {
                Some(id) => json!({ "outcome": { "outcome": "selected", "optionId": id } }),
                // Without an answer for this time only, nothing is allowed: another one would
                // give more than the user approved.
                None => json!({ "outcome": { "outcome": "cancelled" } }),
            },
            Shape::Questions(_) => question::declined(),
        };
        answer(&self.rpc_id, result)
    }

    /// The event that says that it no longer needs an answer.
    fn withdrawn(&self, id: String) -> AgentEvent {
        match self.shape {
            Shape::Permission { .. } => AgentEvent::PermissionCancelled {
                id: PermissionId::new(id),
            },
            Shape::Questions(_) => AgentEvent::QuestionsCancelled {
                id: QuestionId::new(id),
            },
        }
    }
}

/// Requests waiting for the user, shared with whoever answers.
#[derive(Clone, Default)]
pub(crate) struct Pending(Arc<Mutex<HashMap<String, Waiting>>>);

impl Pending {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Waiting>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait(&self, origin: &str, rpc_id: Value, shape: Shape) -> String {
        // The CLI numbers requests from the start each time, so the number is not enough.
        let id = format!("{origin}:{rpc_id}");
        self.lock().insert(id.clone(), Waiting { rpc_id, shape });
        id
    }

    /// Keeps a permission until the user decides.
    pub(crate) fn permission(
        &self,
        origin: &str,
        rpc_id: Value,
        offers: Vec<Offer>,
    ) -> PermissionId {
        let mut shape = (None, None);
        for offer in offers {
            match offer.kind.as_str() {
                "allow_once" => shape.0 = Some(offer.option_id),
                "reject_once" => shape.1 = Some(offer.option_id),
                _ => {}
            }
        }
        let (allow, refuse) = shape;
        PermissionId::new(self.wait(origin, rpc_id, Shape::Permission { allow, refuse }))
    }

    /// Keeps questions until the user answers.
    pub(crate) fn questions(&self, origin: &str, rpc_id: Value, form: Form) -> QuestionId {
        QuestionId::new(self.wait(origin, rpc_id, Shape::Questions(form)))
    }

    /// Takes a request and returns the message that answers it. `None` if it is not waiting.
    pub(crate) fn decide(&self, id: &PermissionId, decision: PermissionDecision) -> Option<Value> {
        let waiting = self.lock().remove(id.as_str())?;
        // The session manager has already turned "always" into a plain allow.
        Some(waiting.decide(decision != PermissionDecision::Deny))
    }

    /// Like [`decide`](Self::decide), for questions.
    pub(crate) fn reply(&self, id: &QuestionId, reply: &QuestionReply) -> Option<Value> {
        let waiting = self.lock().remove(id.as_str())?;
        let Shape::Questions(form) = &waiting.shape else {
            return Some(waiting.decide(false));
        };
        Some(answer(&waiting.rpc_id, form.fill(reply)))
    }

    /// Takes a request the CLI no longer waits for. Returns the event that says so.
    pub(crate) fn cancelled(&self, rpc_id: &Value) -> Option<AgentEvent> {
        let mut waiting = self.lock();
        let id = waiting
            .iter()
            .find(|(_, waiting)| waiting.rpc_id == *rpc_id)
            .map(|(id, _)| id.clone())?;
        let cancelled = waiting.remove(&id)?;
        Some(cancelled.withdrawn(id))
    }

    /// Whether nothing waits for the user.
    pub(crate) fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    /// Refuses everything that waits. Returns the events that say so and the messages that do it.
    pub(crate) fn withdraw(&self) -> Vec<(AgentEvent, Value)> {
        let waiting = std::mem::take(&mut *self.lock());
        let withdrawn = waiting.into_iter().map(|(id, waiting)| {
            let reply = waiting.decide(false);
            (waiting.withdrawn(id), reply)
        });
        withdrawn.collect()
    }
}
