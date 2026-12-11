//! The session manager against a driver the tests control event by event.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use kira_core::{
    AgentDriver, AgentEvent, AgentSession, Capabilities, DriverFuture, Error as AgentError,
    Message, Model, ModelId, PermissionMode, ProviderId, ResumeToken, Role, SessionConfig,
    SessionHandle, SessionId, SessionState, Subagent, SubagentId,
};
use kira_sessions::{Change, Error, SessionManager, SessionUpdate, Workspace};
use kira_storage::{NewSession, ProjectId, Storage};
use tokio::sync::{broadcast, mpsc};

type Events = Arc<Mutex<Option<mpsc::Sender<AgentEvent>>>>;

/// One agent the driver started.
#[derive(Clone)]
struct Agent {
    /// `None` once stopped.
    events: Events,
    resumed_with: Option<ResumeToken>,
}

impl Agent {
    async fn emit(&self, event: AgentEvent) {
        let sender = self.events.lock().expect("lock").clone();
        sender
            .expect("running")
            .send(event)
            .await
            .expect("listened");
    }

    fn is_stopped(&self) -> bool {
        self.events.lock().expect("lock").is_none()
    }
}

#[derive(Default)]
struct TestDriver {
    agents: Mutex<Vec<Agent>>,
}

impl TestDriver {
    fn agent(&self, index: usize) -> Agent {
        self.agents.lock().expect("lock")[index].clone()
    }

    fn open(&self, resumed_with: Option<ResumeToken>) -> AgentSession {
        let (sender, events) = mpsc::channel(16);
        let shared: Events = Arc::new(Mutex::new(Some(sender)));
        self.agents.lock().expect("lock").push(Agent {
            events: Arc::clone(&shared),
            resumed_with,
        });
        AgentSession {
            handle: Box::new(TestHandle(shared)),
            events,
        }
    }
}

impl AgentDriver for TestDriver {
    fn id(&self) -> ProviderId {
        ProviderId::new("test")
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn models(&self) -> DriverFuture<'_, Vec<Model>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn start(&self, _: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(async { Ok(self.open(None)) })
    }

    fn resume(&self, token: ResumeToken, _: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(async { Ok(self.open(Some(token))) })
    }
}

struct TestHandle(Events);

impl SessionHandle for TestHandle {
    fn send<'a>(&'a self, _: &'a str) -> DriverFuture<'a, ()> {
        Box::pin(async {
            match *self.0.lock().expect("lock") {
                Some(_) => Ok(()),
                None => Err(AgentError::SessionClosed),
            }
        })
    }

    fn stop(&self) -> DriverFuture<'_, ()> {
        Box::pin(async {
            self.0.lock().expect("lock").take();
            Ok(())
        })
    }
}

struct App {
    driver: Arc<TestDriver>,
    storage: Storage,
    manager: SessionManager,
    updates: broadcast::Receiver<SessionUpdate>,
    project: ProjectId,
}

impl App {
    async fn new() -> Self {
        let driver = Arc::new(TestDriver::default());
        let storage = Storage::open_in_memory().await.expect("storage");
        let project = storage
            .add_project("code".into(), "/code".into())
            .await
            .expect("project")
            .id;
        let manager = SessionManager::new(storage.clone(), vec![driver.clone()]);
        let updates = manager.subscribe();
        Self {
            driver,
            storage,
            manager,
            updates,
            project,
        }
    }

    async fn session(&self) -> SessionId {
        self.manager
            .create(NewSession {
                project_id: self.project.clone(),
                title: "t".into(),
                provider: ProviderId::new("test"),
                model: ModelId::new("m"),
                permission_mode: PermissionMode::Ask,
                working_dir: "/code".into(),
            })
            .await
            .expect("session")
            .id
    }

    /// Waits until the manager announces `change` for the session.
    async fn wait_for(&mut self, id: &SessionId, change: Change) {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let update = self.updates.recv().await.expect("updates");
                if &update.session_id == id && update.change == change {
                    return;
                }
            }
        })
        .await
        .expect("the change happens");
    }

    async fn state(&self, id: &SessionId) -> SessionState {
        self.storage
            .session(id.clone())
            .await
            .expect("stored")
            .state
    }

    async fn history(&self, id: &SessionId) -> Vec<String> {
        self.storage
            .messages(id.clone(), None, 0)
            .await
            .expect("history")
            .items
            .into_iter()
            .map(|stored| stored.message.text)
            .collect()
    }
}

fn reply(text: &str) -> AgentEvent {
    AgentEvent::Message {
        message: Message {
            role: Role::Assistant,
            text: text.to_owned(),
        },
    }
}

fn event(event: AgentEvent) -> Change {
    Change::Event { event }
}

const DONE: Change = Change::State {
    state: SessionState::Done,
};

#[tokio::test]
async fn sessions_run_in_parallel_without_mixing() {
    let mut app = App::new().await;
    let (first, second) = (app.session().await, app.session().await);
    app.manager.send(&first, "one".into()).await.expect("sends");
    app.manager
        .send(&second, "two".into())
        .await
        .expect("sends");
    assert_eq!(app.manager.active_sessions(), 2);

    // The second finishes while the first keeps working.
    let agent = app.driver.agent(1);
    agent.emit(reply("reply two")).await;
    agent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&second, event(AgentEvent::TurnCompleted))
        .await;

    assert_eq!(app.state(&first).await, SessionState::Working);
    assert_eq!(app.state(&second).await, SessionState::Done);
    assert_eq!(app.history(&first).await, ["one"]);
    assert_eq!(app.history(&second).await, ["two", "reply two"]);
    assert_eq!(app.manager.active_sessions(), 1);
}

#[tokio::test]
async fn stopping_ends_the_agent_and_the_next_message_resumes_it() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "hi".into()).await.expect("sends");
    let started = AgentEvent::Started {
        resume_token: Some(ResumeToken::new("conversation")),
    };
    app.driver.agent(0).emit(started.clone()).await;
    app.wait_for(&id, event(started)).await;

    app.manager.stop(&id).await.expect("stops");
    assert!(app.driver.agent(0).is_stopped());
    assert_eq!(app.state(&id).await, SessionState::Done);

    app.manager.send(&id, "again".into()).await.expect("sends");
    assert_eq!(
        app.driver.agent(1).resumed_with,
        Some(ResumeToken::new("conversation"))
    );
    assert_eq!(app.state(&id).await, SessionState::Working);
}

#[tokio::test]
async fn tracks_subagents_until_they_finish() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");
    let subagent = Subagent {
        id: SubagentId::new("a"),
        name: "Write tests".into(),
    };

    let started = AgentEvent::SubagentStarted {
        subagent: subagent.clone(),
    };
    app.driver.agent(0).emit(started.clone()).await;
    app.wait_for(&id, event(started)).await;
    let running = app.manager.subagents(&id);
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].subagent, subagent);

    let finished = AgentEvent::SubagentFinished { id: subagent.id };
    app.driver.agent(0).emit(finished.clone()).await;
    app.wait_for(&id, event(finished)).await;
    assert!(app.manager.subagents(&id).is_empty());
}

#[tokio::test]
async fn an_agent_that_exits_leaves_the_session_done() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");

    app.driver.agent(0).events.lock().expect("lock").take();
    app.wait_for(&id, DONE).await;

    app.manager
        .send(&id, "again".into())
        .await
        .expect("restarts");
}

#[tokio::test]
async fn suggests_a_worktree_only_while_the_project_is_busy() {
    let app = App::new().await;
    let id = app.session().await;
    let suggestion = || app.manager.suggested_workspace(&app.project);
    assert_eq!(suggestion(), Workspace::ProjectFolder);

    app.manager.send(&id, "go".into()).await.expect("sends");
    assert_eq!(suggestion(), Workspace::NewWorktree);

    app.manager.stop(&id).await.expect("stops");
    assert_eq!(suggestion(), Workspace::ProjectFolder);
}

#[tokio::test]
async fn shutdown_stops_every_agent_and_refuses_new_ones() {
    let app = App::new().await;
    let (first, second) = (app.session().await, app.session().await);
    app.manager.send(&first, "one".into()).await.expect("sends");
    app.manager
        .send(&second, "two".into())
        .await
        .expect("sends");

    app.manager.shutdown().await.expect("shuts down");

    assert!(app.driver.agent(0).is_stopped());
    assert!(app.driver.agent(1).is_stopped());
    assert_eq!(app.manager.active_sessions(), 0);
    assert!(matches!(
        app.manager.send(&first, "late".into()).await,
        Err(Error::ShuttingDown)
    ));
}
