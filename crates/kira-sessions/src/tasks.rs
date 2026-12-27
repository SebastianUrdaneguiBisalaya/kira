//! Tools of Kira for the agent of a session: it gives tasks to other agents.
//!
//! Here is what the agent can ask for; `child` does the work.

use std::sync::{Arc, Weak};

use kira_core::{AgentDriver, PermissionMode, ProviderId, SessionId, TOOL_SERVER};
use kira_mcp::{Access, CallError, Server, Tool, ToolFuture, Tools};
use kira_storage::{AgentModel, NewTask, SessionRecord, TaskState};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Error, Result, SessionManager, Shared,
    child::{MAX_WORKING, Stop, shorten},
};

pub(crate) const START: &str = "start_task";
const READ: &str = "read_task";
const CANCEL: &str = "cancel_task";

/// Characters of a title, which is shown in one line.
const MAX_TITLE: usize = 80;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartInput {
    agent: ProviderId,
    title: String,
    prompt: String,
    #[serde(default)]
    changes_files: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskInput {
    task: i64,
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
                    let (session, input) = (session.clone(), read(input)?);
                    // On its own, so that an agent that hangs up leaves no task half started.
                    tokio::spawn(async move { manager.start_task(&session, input).await })
                        .await
                        .unwrap_or(Err(Error::Interrupted))
                }
                READ => {
                    let TaskInput { task } = read(input)?;
                    manager.read_task(session, task).await
                }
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
        let plans = record.permission_mode == PermissionMode::Plan;
        let writes = if plans {
            "While you plan, tasks only read: leave `changes_files` out."
        } else {
            "By default it only reads your folder. With `changes_files` it works in a git worktree \
             of its own that starts at the last commit, so it does not see changes without a \
             commit. Its result says where its changes are: bringing them to your folder is up to \
             you."
        };
        let start = Tool {
            name: START,
            description: format!(
                "Gives a task to another coding agent, which works on it while you go on. It knows \
                 nothing of this conversation, so write everything it needs in the prompt. Returns \
                 the number of the task at once. When the task ends, Kira sends you its result as a \
                 message, also if you already ended your turn: do not wait for it nor ask for it \
                 again and again. At most {MAX_WORKING} work at the same time. {writes} Agents: \
                 {}.",
                names.join(", ")
            ),
            input: json!({
                "type": "object",
                "properties": {
                    "agent": { "type": "string", "enum": ids },
                    "title": {
                        "type": "string",
                        "description": "What the task is, in a few words, for the user.",
                    },
                    "prompt": { "type": "string", "description": "The whole task." },
                    "changes_files": {
                        "type": "boolean",
                        "description": "Whether it has to change files. If not, it only reads.",
                    },
                },
                "required": ["agent", "title", "prompt"],
                "additionalProperties": false,
            }),
            // It uses the account of the user, who approves it except while planning, when
            // nobody is asked and only what reads is allowed.
            read_only: plans,
        };
        let follow = Tool {
            name: READ,
            description: "Reads the state of a task: working, done, failed, cancelled or \
                          interrupted, and its result once it ended. It does not wait."
                .to_owned(),
            input: task.clone(),
            read_only: true,
        };
        let cancel = Tool {
            name: CANCEL,
            description: "Cancels a task that is still working. The changes it made to files stay."
                .to_owned(),
            input: task,
            read_only: true,
        };
        Ok(vec![start, follow, cancel])
    }

    /// Agents that can do a task: installed, not turned off by the user, and able to only read.
    pub(crate) async fn task_agents(&self) -> Result<Vec<&Arc<dyn AgentDriver>>> {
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

    async fn start_task(&self, session: &SessionId, input: StartInput) -> Result<Value> {
        let StartInput {
            agent,
            title,
            prompt,
            changes_files,
        } = input;
        let title: String = title.trim().chars().take(MAX_TITLE).collect();
        if title.is_empty() || prompt.trim().is_empty() {
            return Err(Error::EmptyTask);
        }
        let record = self.shared.storage.session(session.clone()).await?;
        if changes_files && record.permission_mode == PermissionMode::Plan {
            return Err(Error::OnlyReads);
        }
        let agents = self.task_agents().await?;
        let driver = agents.into_iter().find(|driver| driver.id() == agent);
        let driver = driver.ok_or_else(|| Error::UnknownProvider(agent.clone()))?;
        let driver = Arc::clone(driver);
        let AgentModel { model, effort } = self.task_model(&record, driver.as_ref()).await?;
        let task = NewTask {
            title,
            prompt,
            agent,
            model,
            effort,
            changes_files,
        };
        let id = self.start_child(record, driver, task).await?;
        Ok(json!({ "task": id, "state": TaskState::Working.as_str() }))
    }

    /// The model of a task: what the user chose for that agent in this session or in the
    /// settings, the one of new sessions if it is of that agent, or else its first one. The message
    /// box shows the same.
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
        let mut settings = storage.settings().await?;
        if let Some(chosen) = settings.agent_models.remove(&agent) {
            return Ok(chosen);
        }
        if let Some(model) = settings.session_model
            && settings.session_provider == Some(agent)
        {
            return Ok(AgentModel {
                model,
                effort: None,
            });
        }
        let first = driver.models().await?.into_iter().next();
        let model = first.ok_or(Error::NoModel)?.id;
        Ok(AgentModel {
            model,
            effort: None,
        })
    }

    async fn read_task(&self, session: &SessionId, id: i64) -> Result<Value> {
        let task = match self.shared.storage.task(session.clone(), id).await {
            Ok(task) => task,
            Err(kira_storage::Error::NotFound) => return Err(Error::UnknownTask),
            Err(error) => return Err(error.into()),
        };
        let mut told = json!({
            "task": task.id,
            "title": task.task.title,
            "agent": task.task.agent,
            "state": task.state.as_str(),
        });
        let details = [
            ("result", task.result.as_deref().map(shorten)),
            ("error", task.error),
            ("branch", task.branch),
            (
                "worktree",
                task.worktree.map(|path| path.display().to_string()),
            ),
        ];
        for (name, value) in details {
            if let Some(value) = value {
                told[name] = value.into();
            }
        }
        Ok(told)
    }

    /// What the agent of a task wrote: so far while it works, and all of it once it ended. `None`
    /// if it wrote nothing.
    ///
    /// # Errors
    ///
    /// Fails if the session has no such task or the history cannot be read.
    pub async fn task_text(&self, session: &SessionId, id: i64) -> Result<Option<String>> {
        let children = self.shared.children(session);
        if let Some(child) = children.into_iter().find(|child| child.id() == id) {
            let text = child.answer().text().to_owned();
            return Ok((!text.is_empty()).then_some(text));
        }
        Ok(self.shared.storage.task(session.clone(), id).await?.result)
    }

    async fn cancel_task(&self, session: &SessionId, id: i64) -> Result<Value> {
        let children = self.shared.children(session);
        if let Some(child) = children.into_iter().find(|child| child.id() == id) {
            child.stop(Stop::Parent).await;
        }
        self.read_task(session, id).await
    }
}
