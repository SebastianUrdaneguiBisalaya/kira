//! Tools of Kira for the agent of a session: it gives tasks to other agents.
//!
//! For now a task only reads, and its result waits here until it is asked for. Tasks live in
//! memory, and end with the agent that gave them.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Weak},
};

use kira_core::{AgentDriver, PermissionMode, Prompt, ProviderId, SessionId, TOOL_SERVER};
use kira_mcp::{Access, CallError, Server, Tool, ToolFuture, Tools};
use kira_storage::{AgentModel, SessionRecord};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Error, Result, SessionManager, Shared,
    guest::{Entered, Guest, Task, run},
};

const START: &str = "start_task";
const READ: &str = "read_task";
const CANCEL: &str = "cancel_task";

/// Tasks of one session that can work at once. Each is a process of its own.
pub(crate) const MAX_WORKING: usize = 4;
/// Tasks remembered for each session; the oldest that ended are forgotten.
const MAX_KEPT: usize = 32;
/// Characters of a result given to the agent, which has to fit in its context.
const MAX_RESULT: usize = 40_000;

/// Said before the task, since the agent that does it knows nothing else.
const ROLE: &str = "Another coding agent gives you this task. Only read: do not change files or \
                    anything else. Your last message is the result it gets.\n\n";

/// A task given by the agent of a session.
struct Given {
    id: u64,
    agent: ProviderId,
    state: State,
}

enum State {
    Working,
    Done(String),
    Failed(String),
    Cancelled,
}

/// The tasks of every session.
#[derive(Default)]
pub(crate) struct Book {
    last_id: u64,
    /// Oldest first. There is an entry only for sessions whose agent has the tools or had them.
    given: HashMap<SessionId, VecDeque<Given>>,
}

impl Book {
    /// Forgets the tasks of a deleted session.
    pub(crate) fn forget(&mut self, session: &SessionId) {
        self.given.remove(session);
    }

    fn add(&mut self, session: &SessionId, id: u64, agent: ProviderId) {
        let tasks = self.given.entry(session.clone()).or_default();
        if tasks.len() >= MAX_KEPT
            && let Some(oldest) = tasks
                .iter()
                .position(|task| !matches!(task.state, State::Working))
        {
            tasks.remove(oldest);
        }
        let state = State::Working;
        tasks.push_back(Given { id, agent, state });
    }

    fn find(&mut self, session: &SessionId, id: u64) -> Option<&mut Given> {
        let tasks = self.given.get_mut(session)?;
        tasks.iter_mut().find(|task| task.id == id)
    }
}

impl Given {
    fn describe(&self) -> Value {
        let mut told = json!({ "task": self.id, "agent": self.agent });
        match &self.state {
            State::Working => told["state"] = "working".into(),
            State::Done(result) => {
                told["state"] = "done".into();
                told["result"] = result.as_str().into();
            }
            State::Failed(error) => {
                told["state"] = "failed".into();
                told["error"] = error.as_str().into();
            }
            State::Cancelled => told["state"] = "cancelled".into(),
        }
        told
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartInput {
    agent: ProviderId,
    prompt: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskInput {
    task: u64,
}

/// Whether the agent asks to use a tool of Kira that needs no approval: following or cancelling
/// a task it was already allowed to start. Every driver names the tools of MCP servers like this.
pub(crate) fn needs_no_approval(tool: &str) -> bool {
    let own = tool
        .strip_prefix("mcp__")
        .and_then(|rest| rest.strip_prefix(TOOL_SERVER))
        .and_then(|rest| rest.strip_prefix("__"));
    matches!(own, Some(READ | CANCEL))
}

/// The tools, as the server calls them. It does not keep the sessions alive.
struct SessionTools(Weak<Shared>);

impl SessionTools {
    fn manager(&self) -> Option<SessionManager> {
        self.0.upgrade().map(|shared| SessionManager { shared })
    }
}

impl Tools for SessionTools {
    fn list<'a>(&'a self, session: &'a SessionId) -> ToolFuture<'a, Vec<Tool>> {
        Box::pin(async move {
            let Some(manager) = self.manager() else {
                return Vec::new();
            };
            // Without the session there is nobody to give tasks for.
            manager.tools(session).await.unwrap_or_default()
        })
    }

    fn call<'a>(
        &'a self,
        session: &'a SessionId,
        name: &'a str,
        input: Value,
    ) -> ToolFuture<'a, std::result::Result<Value, CallError>> {
        Box::pin(async move {
            let failed = |error: Error| CallError::Failed(error.to_string());
            let manager = self.manager().ok_or_else(|| failed(Error::ShuttingDown))?;
            match name {
                START => {
                    let StartInput { agent, prompt } = read(input)?;
                    manager.start_task(session, &agent, &prompt).await
                }
                READ => manager.read_task(session, read::<TaskInput>(input)?.task),
                CANCEL => {
                    let TaskInput { task } = read(input)?;
                    manager.cancel_task(session, task).await
                }
                _ => return Err(CallError::UnknownTool),
            }
            .map_err(failed)
        })
    }
}

fn read<T: serde::de::DeserializeOwned>(input: Value) -> std::result::Result<T, CallError> {
    serde_json::from_value(input)
        .map_err(|error| CallError::Failed(format!("invalid input: {error}")))
}

impl Shared {
    /// Lets the agent of a session give tasks.
    pub(crate) fn attach_tasks(&self, session: &SessionId) {
        self.registry().giving.insert(session.clone());
    }

    /// Stops the agent of a session from giving tasks. Returns those still working, to be
    /// stopped. Both at once, so that no task starts in between.
    pub(crate) fn detach_tasks(&self, session: &SessionId) -> Vec<Arc<Guest>> {
        let mut registry = self.registry();
        registry.giving.remove(session);
        let working = registry.guests.iter();
        working
            .filter(|((id, task), _)| id == session && matches!(task, Task::Given(_)))
            .map(|(_, guest)| Arc::clone(guest))
            .collect()
    }
}

/// Stops tasks together, waiting until nothing of them is left running.
pub(crate) async fn stop_all(tasks: Vec<Arc<Guest>>) {
    for task in &tasks {
        task.ask_to_stop();
    }
    for task in tasks {
        task.stop().await;
    }
}

impl SessionManager {
    /// Access to the tools for the agent of a session. The server starts with the first one.
    /// `None` if it cannot: the session works without them.
    pub(crate) async fn open_tools(&self, session: &SessionId) -> Option<Access> {
        let mut server = self.shared.tool_server.lock().await;
        // Checked under the lock `shutdown` takes to stop it.
        if self.shared.registry().shutting_down {
            return None;
        }
        if server.is_none() {
            let tools = Arc::new(SessionTools(Arc::downgrade(&self.shared)));
            *server = Server::start(tools).await.ok();
        }
        server.as_ref()?.open(session.clone()).ok()
    }

    /// Stops the server of the tools, if it is running.
    pub(crate) async fn close_tools(&self) {
        let server = self.shared.tool_server.lock().await.take();
        if let Some(server) = server {
            server.stop().await;
        }
    }

    async fn tools(&self, session: &SessionId) -> Result<Vec<Tool>> {
        let record = self.shared.storage.session(session.clone()).await?;
        let agents = self.task_agents().await?;
        let names: Vec<_> = agents
            .iter()
            .map(|driver| format!("`{}` ({})", driver.id(), driver.name()))
            .collect();
        let ids: Vec<_> = agents.iter().map(|driver| driver.id()).collect();
        let task = json!({
            "type": "object",
            "properties": {
                "task": { "type": "integer", "description": "The number start_task returned." },
            },
            "required": ["task"],
            "additionalProperties": false,
        });
        let start = Tool {
            name: START,
            description: format!(
                "Gives a task to another coding agent, which works on it in the same folder while \
                 you go on. It only reads: it cannot change files. It knows nothing of this \
                 conversation, so write everything it needs in the prompt. Returns the number of \
                 the task at once, without its result. At most {MAX_WORKING} work at the same \
                 time. Agents: {}.",
                names.join(", ")
            ),
            input: json!({
                "type": "object",
                "properties": {
                    "agent": { "type": "string", "enum": ids },
                    "prompt": { "type": "string", "description": "The whole task." },
                },
                "required": ["agent", "prompt"],
                "additionalProperties": false,
            }),
            // It uses the account of the user, who approves it except while planning, when
            // nobody is asked and only what reads is allowed.
            read_only: record.permission_mode == PermissionMode::Plan,
        };
        let follow = Tool {
            name: READ,
            description: "Reads the state of a task: working, done, failed or cancelled, and its \
                          result once it is done. It does not wait: while the task works, do \
                          something else before reading it again."
                .to_owned(),
            input: task.clone(),
            read_only: true,
        };
        let cancel = Tool {
            name: CANCEL,
            description: "Cancels a task that is still working. Its result is lost.".to_owned(),
            input: task,
            read_only: true,
        };
        Ok(vec![start, follow, cancel])
    }

    /// Agents that can do a task: installed, not turned off by the user, and able to only read.
    async fn task_agents(&self) -> Result<Vec<&Arc<dyn AgentDriver>>> {
        let disabled = self.shared.storage.settings().await?.disabled_agents;
        let mut agents: Vec<_> = self
            .shared
            .drivers
            .iter()
            .filter(|(id, driver)| {
                let modes = driver.capabilities().permission_modes;
                !disabled.contains(id)
                    && modes.contains(&PermissionMode::Plan)
                    && driver.is_installed()
            })
            .collect();
        agents.sort_by_key(|(id, _)| id.as_str());
        Ok(agents.into_iter().map(|(_, driver)| driver).collect())
    }

    async fn start_task(
        &self,
        session: &SessionId,
        agent: &ProviderId,
        prompt: &str,
    ) -> Result<Value> {
        if prompt.trim().is_empty() {
            return Err(Error::EmptyTask);
        }
        let record = self.shared.storage.session(session.clone()).await?;
        let agents = self.task_agents().await?;
        let driver = agents.into_iter().find(|driver| &driver.id() == agent);
        let driver = driver.ok_or_else(|| Error::UnknownProvider(agent.clone()))?;
        let driver = Arc::clone(driver);
        let chosen = self.task_model(&record, driver.as_ref()).await?;

        let id = {
            let mut registry = self.shared.registry();
            registry.tasks.last_id += 1;
            registry.tasks.last_id
        };
        let entered = self.enter(session, Task::Given(id), agent)?;
        let shared = Arc::clone(&self.shared);
        let prompt = Prompt::from(format!("{ROLE}{prompt}").as_str());
        tokio::spawn(async move {
            let outcome = run(&shared, &entered, driver.as_ref(), &record, chosen, &prompt).await;
            finish(&shared, &entered, id, outcome);
        });
        Ok(json!({ "task": id, "state": "working" }))
    }

    /// The model of a task: what the user chose for that agent in this session or in the
    /// settings, or else its first one.
    async fn task_model(
        &self,
        record: &SessionRecord,
        driver: &dyn AgentDriver,
    ) -> Result<AgentModel> {
        let agent = driver.id();
        let storage = &self.shared.storage;
        if let Some(chosen) = storage
            .guest_models(record.id.clone())
            .await?
            .remove(&agent)
        {
            return Ok(chosen);
        }
        if agent == record.provider {
            return Ok(AgentModel {
                model: record.model.clone(),
                effort: record.effort,
            });
        }
        if let Some(chosen) = storage.settings().await?.agent_models.remove(&agent) {
            return Ok(chosen);
        }
        let first = driver.models().await?.into_iter().next();
        let model = first.ok_or(Error::NoModel)?.id;
        Ok(AgentModel {
            model,
            effort: None,
        })
    }

    fn read_task(&self, session: &SessionId, id: u64) -> Result<Value> {
        let mut registry = self.shared.registry();
        let task = registry.tasks.find(session, id);
        task.map(|task| task.describe()).ok_or(Error::UnknownTask)
    }

    async fn cancel_task(&self, session: &SessionId, id: u64) -> Result<Value> {
        self.stop_task(session, Task::Given(id)).await;
        self.read_task(session, id)
    }
}

/// Writes a task down as it takes its place.
pub(crate) fn note(book: &mut Book, session: &SessionId, task: Task, agent: &ProviderId) {
    if let Task::Given(id) = task {
        book.add(session, id, agent.clone());
    }
}

/// Keeps the result of a task and gives its place back.
fn finish(shared: &Shared, entered: &Entered, id: u64, outcome: Result<bool>) {
    let mut result = entered.guest.take_answer();
    if let Some((end, _)) = result.char_indices().nth(MAX_RESULT) {
        result.truncate(end);
        result.push_str(" […]");
    }
    let (session, _) = &entered.key;
    let mut registry = shared.registry();
    registry.guests.remove(&entered.key);
    if let Some(task) = registry.tasks.find(session, id) {
        task.state = match outcome {
            Ok(true) => State::Done(result),
            Ok(false) => State::Cancelled,
            Err(error) => State::Failed(error.to_string()),
        };
    }
}
