//! The session manager against a driver the tests control event by event.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use kira_core::{
    AgentDriver, AgentEvent, AgentSession, Capabilities, DriverFuture, Effort, Error as AgentError,
    Image, Message, Model, ModelId, PermissionDecision, PermissionId, PermissionMode,
    PermissionRequest, Prompt, ProviderId, Question, QuestionId, QuestionReply, QuestionRequest,
    ResumeToken, Role, SessionConfig, SessionHandle, SessionId, SessionState, Subagent, SubagentId,
    ToolServer, Usage, UsageLimit,
};
use kira_git::{Removal, Repository};
use kira_sessions::{
    Change, Error, LeftoverState, Review, SessionManager, SessionUpdate, Workspace,
};
use kira_storage::{
    AgentModel, NewSession, ProjectId, ProviderLimits, Storage, TaskRecord, TaskState, TaskSummary,
    Turn, TurnResult,
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::{Semaphore, broadcast, mpsc},
};

type Events = Arc<Mutex<Option<mpsc::Sender<AgentEvent>>>>;
type Answers = Arc<Mutex<Vec<(PermissionId, PermissionDecision)>>>;
type Replies = Arc<Mutex<Vec<(QuestionId, QuestionReply)>>>;
type Stopped = Arc<Mutex<Vec<SubagentId>>>;

/// One agent the driver started.
#[derive(Clone)]
struct Agent {
    /// `None` once stopped.
    events: Events,
    resumed_with: Option<ResumeToken>,
    /// Permission answers it received.
    answers: Answers,
    replies: Replies,
    /// Subagents it was asked to stop.
    stopped: Stopped,
    mode: PermissionMode,
    /// The folder it works in.
    dir: std::path::PathBuf,
    effort: Option<Effort>,
    /// Where it finds Kira's tools.
    tools: Option<ToolServer>,
    /// Text of the messages it received.
    prompts: Arc<Mutex<Vec<String>>>,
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

struct TestDriver {
    id: &'static str,
    tools: bool,
    agents: Mutex<Vec<Agent>>,
    /// What it says of its account, once for each time it is asked. Fails when there is no more.
    limits: Mutex<Vec<Vec<UsageLimit>>>,
    /// The title it writes. Fails without one.
    title: Mutex<Option<&'static str>>,
    /// What it was asked to write titles from.
    titled: Mutex<Vec<String>>,
    /// Holds the answer back until the test lets it go.
    title_gate: Semaphore,
}

impl TestDriver {
    fn new(id: &'static str) -> Arc<Self> {
        Arc::new(Self {
            id,
            tools: true,
            agents: Mutex::default(),
            limits: Mutex::default(),
            title: Mutex::default(),
            titled: Mutex::default(),
            title_gate: Semaphore::new(0),
        })
    }

    fn agent(&self, index: usize) -> Agent {
        self.agents.lock().expect("lock")[index].clone()
    }

    fn open(&self, resumed_with: Option<ResumeToken>, config: &SessionConfig) -> AgentSession {
        let (sender, events) = mpsc::channel(16);
        let shared: Events = Arc::new(Mutex::new(Some(sender)));
        let answers = Answers::default();
        let replies = Replies::default();
        let stopped = Stopped::default();
        let prompts = Arc::default();
        self.agents.lock().expect("lock").push(Agent {
            events: Arc::clone(&shared),
            resumed_with,
            answers: Arc::clone(&answers),
            replies: Arc::clone(&replies),
            stopped: Arc::clone(&stopped),
            mode: config.permission_mode,
            dir: config.working_dir.clone(),
            effort: config.effort,
            tools: config.tools.clone(),
            prompts: Arc::clone(&prompts),
        });
        AgentSession {
            handle: Box::new(TestHandle {
                events: shared,
                answers,
                replies,
                stopped,
                prompts,
            }),
            events,
        }
    }
}

impl AgentDriver for TestDriver {
    fn id(&self) -> ProviderId {
        ProviderId::new(self.id)
    }

    fn name(&self) -> String {
        "Test".to_owned()
    }

    fn is_installed(&self) -> bool {
        true
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            permission_modes: vec![PermissionMode::Ask, PermissionMode::Plan],
            efforts: vec![Effort::Low, Effort::High],
            tools: self.tools,
            ..Capabilities::default()
        }
    }

    fn models(&self) -> DriverFuture<'_, Vec<Model>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn limits(&self) -> DriverFuture<'_, Vec<UsageLimit>> {
        let next = self.limits.lock().expect("lock").pop();
        Box::pin(async { next.ok_or(AgentError::Timeout) })
    }

    fn title<'a>(&'a self, message: &'a str) -> DriverFuture<'a, Option<String>> {
        Box::pin(async move {
            self.titled.lock().expect("lock").push(message.to_owned());
            let _open = self.title_gate.acquire().await.expect("open");
            let title = *self.title.lock().expect("lock");
            title
                .map(|title| Some(title.to_owned()))
                .ok_or(AgentError::Timeout)
        })
    }

    fn start(&self, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(async move { Ok(self.open(None, &config)) })
    }

    fn resume(&self, token: ResumeToken, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(async move { Ok(self.open(Some(token), &config)) })
    }
}

struct TestHandle {
    events: Events,
    answers: Answers,
    replies: Replies,
    stopped: Stopped,
    prompts: Arc<Mutex<Vec<String>>>,
}

impl SessionHandle for TestHandle {
    fn send<'a>(&'a self, prompt: &'a Prompt) -> DriverFuture<'a, ()> {
        Box::pin(async {
            self.prompts.lock().expect("lock").push(prompt.text.clone());
            match *self.events.lock().expect("lock") {
                Some(_) => Ok(()),
                None => Err(AgentError::SessionClosed),
            }
        })
    }

    fn respond<'a>(
        &'a self,
        request: &'a PermissionId,
        decision: PermissionDecision,
    ) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let answer = (request.clone(), decision);
            self.answers.lock().expect("lock").push(answer);
            Ok(())
        })
    }

    fn answer<'a>(
        &'a self,
        request: &'a QuestionId,
        reply: &'a QuestionReply,
    ) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let reply = (request.clone(), reply.clone());
            self.replies.lock().expect("lock").push(reply);
            Ok(())
        })
    }

    fn stop_subagent<'a>(&'a self, id: &'a SubagentId) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            self.stopped.lock().expect("lock").push(id.clone());
            Ok(())
        })
    }

    fn stop(&self) -> DriverFuture<'_, ()> {
        Box::pin(async {
            self.events.lock().expect("lock").take();
            Ok(())
        })
    }
}

/// A model for a guest.
fn model(effort: Option<Effort>) -> AgentModel {
    AgentModel {
        model: ModelId::new("m"),
        effort,
    }
}

struct App {
    driver: Arc<TestDriver>,
    /// Another provider, for guests.
    other: Arc<TestDriver>,
    storage: Storage,
    manager: SessionManager,
    updates: broadcast::Receiver<SessionUpdate>,
    project: ProjectId,
    /// Where the worktrees of tasks go.
    worktrees: Folder,
}

/// A temporary folder, created only if something is put there.
struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl App {
    async fn new() -> Self {
        Self::with_approval_timeout(Duration::from_secs(60)).await
    }

    async fn with_approval_timeout(timeout: Duration) -> Self {
        let driver = TestDriver::new("test");
        let other = TestDriver::new("other");
        let storage = Storage::open_in_memory().await.expect("storage");
        let project = storage
            .add_project("code".into(), "/code".into())
            .await
            .expect("project")
            .id;
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let worktrees =
            std::env::temp_dir().join(format!("kira-tasks-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&worktrees);
        let manager = SessionManager::with_approval_timeout(
            storage.clone(),
            vec![driver.clone(), other.clone()],
            worktrees.clone(),
            timeout,
        );
        let updates = manager.subscribe();
        Self {
            driver,
            other,
            storage,
            manager,
            updates,
            project,
            worktrees: Folder(worktrees),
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
                effort: None,
                working_dir: "/code".into(),
                branch: None,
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

    /// Waits until the other provider's agent at `index` has its message.
    async fn guest_at(&self, index: usize) -> Agent {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let agent = self.other.agents.lock().expect("lock").get(index).cloned();
                if let Some(agent) = agent
                    && !agent.prompts.lock().expect("lock").is_empty()
                {
                    return agent;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the guest starts")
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

fn limits(used_percent: f64) -> Vec<UsageLimit> {
    vec![UsageLimit {
        window_minutes: 300,
        used_percent,
        resets_at: None,
    }]
}

/// What is stored when the session's provider and the guests' used that much.
fn stored_limits(own: f64, guest: f64) -> [ProviderLimits; 2] {
    [("other", guest), ("test", own)].map(|(provider, used)| ProviderLimits {
        provider: ProviderId::new(provider),
        limits: limits(used),
    })
}

fn event(event: AgentEvent) -> Change {
    Change::Event { event }
}

const DONE: Change = Change::State {
    state: SessionState::Done,
};

#[tokio::test]
async fn creating_a_session_is_announced() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.wait_for(&id, Change::Created).await;
}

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
        agent: None,
    };

    let started = AgentEvent::SubagentStarted {
        subagent: subagent.clone(),
    };
    app.driver.agent(0).emit(started.clone()).await;
    app.wait_for(&id, event(started)).await;
    let running = app.manager.subagents(&id);
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].subagent, subagent);

    app.manager
        .stop_subagent(&id, &subagent.id)
        .await
        .expect("stops it");
    assert_eq!(
        *app.driver.agent(0).stopped.lock().expect("lock"),
        std::slice::from_ref(&subagent.id)
    );
    assert!(
        app.manager
            .stop_subagent(&id, &SubagentId::new("other"))
            .await
            .is_err()
    );

    let finished = AgentEvent::SubagentFinished { id: subagent.id };
    app.driver.agent(0).emit(finished.clone()).await;
    app.wait_for(&id, event(finished)).await;
    assert!(app.manager.subagents(&id).is_empty());
}

#[tokio::test]
async fn saves_what_each_turn_spends() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");
    let spent = AgentEvent::Usage {
        usage: Usage {
            input_tokens: 10,
            output_tokens: 5,
            cached_input_tokens: 2,
            cost_usd: Some(0.5),
        },
        context_window: Some(200_000),
    };

    for _ in 0..2 {
        app.driver.agent(0).emit(spent.clone()).await;
        app.wait_for(&id, event(spent.clone())).await;
    }

    let total = app.storage.session_usage(id).await.expect("reads");
    assert_eq!((total.input_tokens, total.output_tokens), (20, 10));
    assert_eq!(total.cost_usd, Some(1.0));
}

fn spent(input_tokens: u64) -> AgentEvent {
    AgentEvent::Usage {
        usage: Usage {
            input_tokens,
            ..Usage::default()
        },
        context_window: None,
    }
}

/// Provider, tokens and result of every turn in the history, oldest first.
async fn turns(app: &App) -> Vec<(String, u64, Option<TurnResult>)> {
    let turns = app.storage.latest_turns(99).await.expect("reads");
    let shown = |turn: Turn| {
        assert!(turn.duration.is_some());
        assert_eq!(turn.model, ModelId::new("m"));
        (
            turn.provider.as_str().to_owned(),
            turn.usage.input_tokens,
            turn.result,
        )
    };
    turns.into_iter().rev().map(shown).collect()
}

#[tokio::test]
async fn keeps_each_turn_once_however_it_ends() {
    let own = |tokens, result| ("test".to_owned(), tokens, Some(result));
    let failed = || AgentEvent::Failed {
        message: "no".into(),
    };
    let mut app = App::new().await;
    let id = app.session().await;

    // One that another follows by itself, and that one, which fails.
    app.manager.send(&id, "go".into()).await.expect("sends");
    let agent = app.driver.agent(0);
    for event in [spent(1), spent(2), AgentEvent::TurnFollows] {
        agent.emit(event).await;
    }
    for event in [AgentEvent::TurnCompleted, spent(4), failed()] {
        agent.emit(event).await;
    }
    app.wait_for(&id, DONE).await;
    // Stopping between turns adds nothing.
    app.manager.stop(&id).await.expect("stops");
    app.wait_for(&id, DONE).await;

    app.manager.send(&id, "again".into()).await.expect("sends");
    app.manager.stop(&id).await.expect("stops");
    app.wait_for(&id, DONE).await;
    app.manager.send(&id, "again".into()).await.expect("sends");
    app.driver.agent(2).events.lock().expect("lock").take();
    app.wait_for(&id, DONE).await;
    app.manager.send(&id, "last".into()).await.expect("sends");
    app.manager
        .delete(&id, Removal::Safe)
        .await
        .expect("deletes");

    assert_eq!(
        turns(&app).await,
        [
            own(3, TurnResult::Completed),
            own(4, TurnResult::Failed),
            own(0, TurnResult::Stopped),
            own(0, TurnResult::Failed),
            own(0, TurnResult::Stopped),
        ]
    );
}

#[tokio::test]
async fn the_time_waiting_for_the_user_is_not_work() {
    let mut app = App::new().await;
    let id = blocked_session(&mut app).await;
    let waited = Duration::from_millis(1_000);
    tokio::time::sleep(waited).await;

    app.manager
        .respond(&id, &PermissionId::new("r1"), PermissionDecision::Allow)
        .await
        .expect("answers");
    app.driver.agent(0).emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, DONE).await;

    let turns = app.storage.latest_turns(1).await.expect("reads");
    assert!(turns[0].duration.expect("is measured") < waited);
}

#[tokio::test]
async fn an_agent_that_exits_leaves_the_session_done() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");

    app.driver.agent(0).events.lock().expect("lock").take();
    let message = "The agent exited before it finished".to_owned();
    let event = AgentEvent::Failed { message };
    app.wait_for(&id, Change::Event { event }).await;
    app.wait_for(&id, DONE).await;

    app.manager
        .send(&id, "again".into())
        .await
        .expect("restarts");
}

#[tokio::test]
async fn an_agent_that_exits_between_turns_does_not_fail() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");
    let agent = app.driver.agent(0);
    agent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, DONE).await;

    agent.events.lock().expect("lock").take();
    // Once it is forgotten, the next message starts another.
    tokio::time::timeout(Duration::from_secs(5), async {
        while app.driver.agents.lock().expect("lock").len() < 2 {
            let _ = app.manager.send(&id, "again".into()).await;
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("restarts");
    while let Ok(update) = app.updates.try_recv() {
        assert!(!matches!(
            update.change,
            Change::Event {
                event: AgentEvent::Failed { .. }
            }
        ));
    }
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

fn request(id: &str) -> PermissionRequest {
    PermissionRequest {
        id: PermissionId::new(id),
        subagent: None,
        tool: "Bash".into(),
        summary: "rm file".into(),
        detail: "rm file".into(),
        shows_diff: false,
    }
}

/// Starts a turn in which the agent asks for approval.
async fn blocked_session(app: &mut App) -> SessionId {
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");
    let asked = AgentEvent::PermissionRequested {
        request: request("r1"),
    };
    app.driver.agent(0).emit(asked.clone()).await;
    app.wait_for(&id, event(asked)).await;
    id
}

#[tokio::test]
async fn waits_for_the_user_and_delivers_the_answer_once() {
    let mut app = App::new().await;
    let id = blocked_session(&mut app).await;
    assert_eq!(app.state(&id).await, SessionState::Waiting);
    assert_eq!(app.manager.pending_permissions(&id), [request("r1")]);
    assert!(app.driver.agent(0).answers.lock().expect("lock").is_empty());

    let r1 = PermissionId::new("r1");
    app.manager
        .respond(&id, &r1, PermissionDecision::Deny)
        .await
        .expect("answers");

    assert_eq!(app.state(&id).await, SessionState::Working);
    assert!(app.manager.pending_permissions(&id).is_empty());
    assert!(
        app.manager
            .respond(&id, &r1, PermissionDecision::Allow)
            .await
            .is_err()
    );
    assert_eq!(
        *app.driver.agent(0).answers.lock().expect("lock"),
        [(r1, PermissionDecision::Deny)]
    );
}

#[tokio::test]
async fn allowing_a_tool_always_stops_asking_for_it() {
    let mut app = App::new().await;
    let id = blocked_session(&mut app).await;
    let r1 = PermissionId::new("r1");
    app.manager
        .respond(&id, &r1, PermissionDecision::AllowAlways)
        .await
        .expect("answers");
    // The agent is told a plain allow.
    assert_eq!(
        *app.driver.agent(0).answers.lock().expect("lock"),
        [(r1, PermissionDecision::Allow)]
    );

    // The same tool again: answered without asking.
    let again = AgentEvent::PermissionRequested {
        request: request("r2"),
    };
    app.driver.agent(0).emit(again).await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while app.driver.agent(0).answers.lock().expect("lock").len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("answered by itself");
    assert_eq!(
        app.driver.agent(0).answers.lock().expect("lock")[1],
        (PermissionId::new("r2"), PermissionDecision::Allow)
    );
    assert!(app.manager.pending_permissions(&id).is_empty());
    assert_eq!(app.state(&id).await, SessionState::Working);
}

#[tokio::test]
async fn denies_a_request_nobody_answers() {
    let mut app = App::with_approval_timeout(Duration::from_millis(50)).await;
    let id = blocked_session(&mut app).await;
    let r1 = PermissionId::new("r1");

    let cancelled = AgentEvent::PermissionCancelled { id: r1.clone() };
    app.wait_for(&id, event(cancelled)).await;

    assert_eq!(app.state(&id).await, SessionState::Working);
    assert_eq!(
        *app.driver.agent(0).answers.lock().expect("lock"),
        [(r1, PermissionDecision::Deny)]
    );
}

/// Starts a turn in which the agent asks a question.
async fn asked_session(app: &mut App, blocking: bool) -> (SessionId, QuestionId) {
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");
    let request = QuestionRequest {
        id: QuestionId::new("q1"),
        subagent: None,
        blocking,
        questions: vec![Question {
            header: None,
            text: "Color?".into(),
            options: Vec::new(),
            multiple: false,
        }],
    };
    let asked = AgentEvent::QuestionsAsked {
        request: request.clone(),
    };
    app.driver.agent(0).emit(asked.clone()).await;
    app.wait_for(&id, event(asked)).await;
    assert_eq!(app.state(&id).await, SessionState::Waiting);
    assert_eq!(app.manager.pending_questions(&id), [request]);
    (id, QuestionId::new("q1"))
}

fn red() -> QuestionReply {
    QuestionReply::Answered {
        answers: vec![vec!["Red".into()]],
    }
}

#[tokio::test]
async fn answers_a_paused_agent_once_and_keeps_the_answers() {
    let mut app = App::new().await;
    let (id, q1) = asked_session(&mut app, true).await;

    let invalid = QuestionReply::Answered {
        answers: Vec::new(),
    };
    assert!(app.manager.answer(&id, &q1, invalid).await.is_err());
    assert_eq!(app.manager.pending_questions(&id).len(), 1);

    let answered = app.manager.answer(&id, &q1, red()).await.expect("answers");
    assert_eq!(answered.expect("a message").text, "Color?\nRed");
    assert_eq!(app.state(&id).await, SessionState::Working);
    assert!(app.manager.answer(&id, &q1, red()).await.is_err());

    let agent = app.driver.agent(0);
    assert_eq!(*agent.replies.lock().expect("lock"), [(q1, red())]);
    assert_eq!(*agent.prompts.lock().expect("lock"), ["go"]);
    assert!(app.history(&id).await.contains(&"Color?\nRed".to_owned()));
}

#[tokio::test]
async fn questions_without_a_pause_can_be_answered_after_the_turn() {
    let mut app = App::new().await;
    let (id, q1) = asked_session(&mut app, false).await;
    app.driver.agent(0).emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, event(AgentEvent::TurnCompleted)).await;
    assert_eq!(app.state(&id).await, SessionState::Done);
    assert_eq!(app.manager.pending_questions(&id).len(), 1);

    app.manager.answer(&id, &q1, red()).await.expect("answers");

    assert_eq!(app.state(&id).await, SessionState::Working);
    assert!(app.manager.pending_questions(&id).is_empty());
    let agent = app.driver.agent(0);
    assert_eq!(*agent.prompts.lock().expect("lock"), ["go", "Color?\nRed"]);
    assert!(agent.replies.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn a_question_without_a_pause_does_not_keep_the_session_waiting() {
    let mut app = App::new().await;
    let (id, _) = asked_session(&mut app, false).await;
    let asked = AgentEvent::PermissionRequested {
        request: request("r1"),
    };
    app.driver.agent(0).emit(asked.clone()).await;
    app.wait_for(&id, event(asked)).await;

    let r1 = PermissionId::new("r1");
    let allowed = app.manager.respond(&id, &r1, PermissionDecision::Allow);
    allowed.await.expect("answers");

    assert_eq!(app.state(&id).await, SessionState::Working);
    assert_eq!(app.manager.pending_questions(&id).len(), 1);
}

#[tokio::test]
async fn declining_leaves_nothing_in_the_conversation() {
    for blocking in [true, false] {
        let mut app = App::new().await;
        let (id, q1) = asked_session(&mut app, blocking).await;

        let declined = QuestionReply::Declined;
        let answered = app.manager.answer(&id, &q1, declined).await;

        assert_eq!(answered.expect("declines"), None);
        assert_eq!(app.state(&id).await, SessionState::Working);
        assert_eq!(app.history(&id).await, ["go"]);
        let agent = app.driver.agent(0);
        assert_eq!(
            agent.replies.lock().expect("lock").len(),
            usize::from(blocking)
        );
    }
}

#[tokio::test]
async fn declines_questions_nobody_answers() {
    let mut app = App::with_approval_timeout(Duration::from_millis(50)).await;
    let (id, q1) = asked_session(&mut app, true).await;

    let cancelled = AgentEvent::QuestionsCancelled { id: q1.clone() };
    app.wait_for(&id, event(cancelled)).await;

    assert_eq!(app.state(&id).await, SessionState::Working);
    let agent = app.driver.agent(0);
    assert_eq!(
        *agent.replies.lock().expect("lock"),
        [(q1, QuestionReply::Declined)]
    );
}

#[tokio::test]
async fn a_paused_agents_questions_end_with_its_turn() {
    let mut app = App::new().await;
    let (id, _) = asked_session(&mut app, true).await;

    app.driver.agent(0).emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, event(AgentEvent::TurnCompleted)).await;

    assert!(app.manager.pending_questions(&id).is_empty());
}

#[tokio::test]
async fn stopping_discards_pending_requests() {
    let mut app = App::new().await;
    let id = blocked_session(&mut app).await;

    app.manager.stop(&id).await.expect("stops");

    assert!(app.manager.pending_permissions(&id).is_empty());
    assert!(
        app.manager
            .respond(&id, &PermissionId::new("r1"), PermissionDecision::Allow)
            .await
            .is_err()
    );
    assert!(app.driver.agent(0).answers.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn changes_the_permission_mode_only_between_turns() {
    let app = App::new().await;
    let id = app.session().await;
    let set = |mode| app.manager.set_settings(&id, ModelId::new("m"), mode, None);

    app.manager.send(&id, "go".into()).await.expect("sends");
    assert!(matches!(set(PermissionMode::Plan).await, Err(Error::Busy)));

    app.manager.stop(&id).await.expect("stops");
    assert!(set(PermissionMode::AcceptEdits).await.is_err());
    set(PermissionMode::Plan).await.expect("changes");
    let stored = app.storage.session(id.clone()).await.expect("stored");
    assert_eq!(stored.permission_mode, PermissionMode::Plan);
}

#[tokio::test]
async fn saves_the_effort_and_refuses_one_the_provider_lacks() {
    let app = App::new().await;
    let id = app.session().await;
    let set = |effort| {
        app.manager
            .set_settings(&id, ModelId::new("m"), PermissionMode::Ask, effort)
    };

    assert!(set(Some(Effort::Max)).await.is_err());
    set(Some(Effort::High)).await.expect("changes");
    let stored = app.storage.session(id.clone()).await.expect("stored");
    assert_eq!(stored.effort, Some(Effort::High));

    set(None).await.expect("clears");
    let stored = app.storage.session(id.clone()).await.expect("stored");
    assert_eq!(stored.effort, None);
}

#[tokio::test]
async fn refuses_images_for_a_provider_without_them() {
    let app = App::new().await;
    let id = app.session().await;
    let image = Image::new(b"GIF89a".to_vec()).expect("image");
    let prompt = Prompt::with_images("look", vec![image]).expect("prompt");

    assert!(app.manager.send(&id, prompt).await.is_err());

    assert!(app.history(&id).await.is_empty());
    assert_eq!(app.state(&id).await, SessionState::Done);
}

#[tokio::test]
async fn saves_files_before_each_message_and_restores_them() {
    let mut app = App::new().await;
    let dir = std::env::temp_dir().join(format!("kira-sessions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let init = std::process::Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&dir)
        .status()
        .expect("git runs");
    assert!(init.success());
    let file = dir.join("a.txt");
    std::fs::write(&file, "before").expect("writes");
    let id = app
        .manager
        .create(NewSession {
            project_id: app.project.clone(),
            title: "t".into(),
            provider: ProviderId::new("test"),
            model: ModelId::new("m"),
            permission_mode: PermissionMode::Ask,
            effort: None,
            working_dir: dir.clone(),
            branch: None,
        })
        .await
        .expect("session")
        .id;

    app.manager
        .send(&id, "break it".into())
        .await
        .expect("sends");
    // Nothing changed yet, so there is nothing to go back to.
    let points = app.manager.restore_points(&id).await.expect("reads");
    assert!(points.expect("has git").is_empty());
    std::fs::write(&file, "after").expect("writes");
    let points = app.manager.restore_points(&id).await.expect("reads");
    let point = points.expect("has git")[0].clone();
    assert!(point.message_id.is_some());

    // Not while the agent is working.
    let refused = app.manager.restore(&id, point.id).await;
    assert!(matches!(refused, Err(Error::Busy)));
    assert_eq!(std::fs::read_to_string(&file).expect("reads"), "after");

    app.driver.agent(0).emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, DONE).await;
    app.manager.restore(&id, point.id).await.expect("restores");

    assert_eq!(std::fs::read_to_string(&file).expect("reads"), "before");
    // The files from before restoring are a point of their own. The point
    // restored is the same as the files now, so it is left out.
    let points = app.manager.restore_points(&id).await.expect("reads");
    let points = points.expect("has git");
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].message_id, None);
    std::fs::remove_dir_all(&dir).expect("cleans up");
}

fn read(ids: &[i64]) -> AgentEvent {
    AgentEvent::PromptsRead { ids: ids.to_vec() }
}

#[tokio::test]
async fn a_message_sent_during_a_turn_waits_and_keeps_the_session_working() {
    let mut app = App::new().await;
    let id = app.session().await;
    let first = app.manager.send(&id, "one".into()).await.expect("sends");
    assert!(app.manager.queued(&id).is_empty());
    let second = app.manager.send(&id, "two".into()).await.expect("sends");
    let third = app.manager.send(&id, "three".into()).await.expect("sends");
    assert_eq!(app.manager.queued(&id), [second, third]);
    let agent = app.driver.agent(0);

    // Read in the same turn, between two tools.
    agent.emit(read(&[first, second])).await;
    app.wait_for(&id, event(read(&[first, second]))).await;
    assert_eq!(app.manager.queued(&id), [third]);

    // The turn ends with one waiting: the session is not done.
    agent.emit(AgentEvent::TurnFollows).await;
    agent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, event(AgentEvent::TurnCompleted)).await;
    assert_eq!(app.state(&id).await, SessionState::Working);
    assert_eq!(app.manager.queued(&id), [third]);

    agent.emit(read(&[third])).await;
    agent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, DONE).await;
    assert!(app.manager.queued(&id).is_empty());
    assert_eq!(app.history(&id).await, ["one", "two", "three"]);
}

#[tokio::test]
async fn a_message_the_agent_does_not_count_never_leaves_the_session_working() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "one".into()).await.expect("sends");
    let second = app.manager.send(&id, "two".into()).await.expect("sends");
    let agent = app.driver.agent(0);

    // It arrived just as the turn ended, so the agent did not count it yet.
    agent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, event(read(&[second]))).await;
    app.wait_for(&id, DONE).await;
    assert!(app.manager.queued(&id).is_empty());

    // Its turn starts by itself, and ends.
    agent.emit(read(&[second])).await;
    app.wait_for(
        &id,
        Change::State {
            state: SessionState::Working,
        },
    )
    .await;
    agent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, DONE).await;
}

#[tokio::test]
async fn a_waiting_message_does_not_hide_a_request_for_approval() {
    let mut app = App::new().await;
    let id = blocked_session(&mut app).await;

    let waiting = app.manager.send(&id, "also".into()).await.expect("sends");

    assert_eq!(app.state(&id).await, SessionState::Waiting);
    assert_eq!(app.manager.queued(&id), [waiting]);
    assert_eq!(app.manager.pending_permissions(&id).len(), 1);
}

#[tokio::test]
async fn stopping_gives_back_the_messages_the_agent_never_read() {
    let mut app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "one".into()).await.expect("sends");
    app.driver.agent(0).emit(reply("answer")).await;
    app.wait_for(&id, event(reply("answer"))).await;
    let unread = app.manager.send(&id, "two".into()).await.expect("sends");

    assert_eq!(app.manager.stop(&id).await.expect("stops"), [unread]);

    assert!(app.manager.queued(&id).is_empty());
    assert_eq!(app.state(&id).await, SessionState::Done);
    assert_eq!(app.history(&id).await, ["one", "answer"]);
    assert!(app.manager.stop(&id).await.expect("stops").is_empty());
}

#[tokio::test]
async fn quitting_keeps_the_messages_the_agent_never_read() {
    let app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "one".into()).await.expect("sends");
    app.manager.send(&id, "two".into()).await.expect("sends");

    app.manager.shutdown().await.expect("shuts down");

    assert_eq!(app.history(&id).await, ["one", "two"]);
}

#[tokio::test]
async fn the_messages_that_can_wait_are_bounded() {
    let app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");
    let mut waiting = 0;
    while app.manager.send(&id, "more".into()).await.is_ok() {
        waiting += 1;
        assert!(waiting < 1000, "never refused");
    }

    // What was refused is not in the history either.
    assert_eq!(app.manager.queued(&id).len(), waiting);
    assert_eq!(
        app.storage
            .messages(id, None, 100)
            .await
            .expect("history")
            .items
            .len(),
        waiting + 1
    );
}

#[tokio::test]
async fn sending_returns_the_id_the_message_was_stored_with() {
    let app = App::new().await;
    let id = app.session().await;

    let message = app.manager.send(&id, "hello".into()).await.expect("sends");

    let stored = app.storage.messages(id, None, 0).await.expect("history");
    assert!(
        stored
            .items
            .iter()
            .any(|item| item.id == message && item.message.text == "hello")
    );
}

#[tokio::test]
async fn each_waiting_message_has_its_own_restore_point() {
    let mut app = App::new().await;
    let dir = std::env::temp_dir().join(format!("kira-sessions-queue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("git runs");
        assert!(output.status.success());
        String::from_utf8(output.stdout).expect("text")
    };
    git(&["init", "--quiet"]);
    let file = dir.join("a.txt");
    std::fs::write(&file, "first").expect("writes");
    let id = app
        .manager
        .create(NewSession {
            project_id: app.project.clone(),
            title: "t".into(),
            provider: ProviderId::new("test"),
            model: ModelId::new("m"),
            permission_mode: PermissionMode::Ask,
            effort: None,
            working_dir: dir.clone(),
            branch: None,
        })
        .await
        .expect("session")
        .id;

    let first = app.manager.send(&id, "one".into()).await.expect("sends");
    std::fs::write(&file, "second").expect("writes");
    let second = app.manager.send(&id, "two".into()).await.expect("sends");
    std::fs::write(&file, "third").expect("writes");
    let points = app.manager.restore_points(&id).await.expect("reads");
    let points = points.expect("has git");
    let messages: Vec<_> = points.iter().map(|point| point.message_id).collect();
    assert_eq!(messages, [Some(second), Some(first)]);

    // Giving a message back takes its snapshot with it, and only its own.
    let saved = || git(&["for-each-ref", "refs/kira"]).lines().count();
    assert_eq!(saved(), 2);
    assert_eq!(app.manager.stop(&id).await.expect("stops"), [second]);
    assert_eq!(saved(), 1);
    app.manager
        .restore(&id, points[1].id)
        .await
        .expect("restores");
    assert_eq!(std::fs::read_to_string(&file).expect("reads"), "first");
    app.wait_for(&id, DONE).await;
    std::fs::remove_dir_all(&dir).expect("cleans up");
}

#[tokio::test]
async fn follows_the_branch_of_the_folder() {
    let mut app = App::new().await;
    let dir = std::env::temp_dir().join(format!("kira-sessions-branch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(&dir)
            .status()
            .expect("git runs");
        assert!(status.success());
    };
    git(&["init", "--quiet", "--initial-branch=main"]);
    let new = || NewSession {
        project_id: app.project.clone(),
        title: "t".into(),
        provider: ProviderId::new("test"),
        model: ModelId::new("m"),
        permission_mode: PermissionMode::Ask,
        effort: None,
        working_dir: dir.clone(),
        branch: Some("main".into()),
    };
    let id = app.manager.create(new()).await.expect("session").id;
    let other = app.manager.create(new()).await.expect("session").id;
    let branch = async |id: &SessionId| {
        let record = app.storage.session(id.clone()).await.expect("stored");
        record.branch
    };

    app.manager.send(&id, "switch".into()).await.expect("sends");
    git(&["switch", "--quiet", "--create", "feat/1"]);
    let agent = app.driver.agent(0);
    agent.emit(AgentEvent::TurnCompleted).await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while app.updates.recv().await.expect("updates").change != Change::Branch {}
    })
    .await
    .expect("announced");
    assert_eq!(branch(&id).await.as_deref(), Some("feat/1"));
    assert_eq!(branch(&other).await.as_deref(), Some("feat/1"));

    // Switched outside any session, such as in a terminal.
    git(&["switch", "--quiet", "--create", "feat/2"]);
    app.manager.refresh_branches().await.expect("refreshes");
    assert_eq!(branch(&other).await.as_deref(), Some("feat/2"));
    git(&["switch", "--quiet", "--create", "feat/3"]);
    app.manager.refresh_branch(&dir).await.expect("refreshes");
    assert_eq!(branch(&id).await.as_deref(), Some("feat/3"));
    std::fs::remove_dir_all(&dir).expect("cleans up");
}

#[tokio::test]
async fn there_is_no_undo_without_git() {
    let app = App::new().await;
    let id = app.session().await;

    app.manager.send(&id, "hello".into()).await.expect("sends");

    assert_eq!(app.manager.restore_points(&id).await.expect("reads"), None);
}

#[tokio::test]
async fn summarizes_the_skills_and_mcp_tools_of_a_turn() {
    use kira_core::{ExtensionUse, ToolCallId, ToolKind};

    let mut app = App::new().await;
    let id = app.session().await;
    let skill = ToolKind::Skill {
        name: "github".into(),
        plugin: None,
    };
    let mcp = ToolKind::Mcp {
        server: "docs".into(),
        tool: "search".into(),
        plugin: None,
    };
    let tool = |kind: &ToolKind| AgentEvent::ToolStarted {
        id: ToolCallId::new("t"),
        name: "n".into(),
        kind: kind.clone(),
        summary: String::new(),
    };

    // A turn with only built-in tools announces nothing.
    app.manager.send(&id, "read".into()).await.expect("sends");
    let agent = app.driver.agent(0);
    agent.emit(tool(&ToolKind::Builtin)).await;
    agent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, DONE).await;

    app.manager.send(&id, "work".into()).await.expect("sends");
    for kind in [&skill, &mcp, &ToolKind::Builtin, &mcp] {
        agent.emit(tool(kind)).await;
    }
    agent.emit(AgentEvent::TurnCompleted).await;
    let expected = vec![
        ExtensionUse {
            tool: mcp.clone(),
            count: 2,
        },
        ExtensionUse {
            tool: skill.clone(),
            count: 1,
        },
    ];
    let messages = app
        .storage
        .messages(id.clone(), None, 0)
        .await
        .expect("history");
    let ids: Vec<i64> = messages.items.iter().map(|m| m.id).collect();
    let second = ids[1];
    app.wait_for(
        &id,
        Change::Extensions {
            extensions: kira_storage::TurnExtensions {
                message_id: second,
                uses: expected.clone(),
            },
        },
    )
    .await;

    let stored = app.storage.extensions(id, ids).await.expect("reads");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].message_id, second);
    assert_eq!(stored[0].uses, expected);
}

/// A project that is a git repository with one commit, in a temporary folder.
struct Project {
    base: std::path::PathBuf,
    id: ProjectId,
}

impl Project {
    async fn new(app: &App) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("kira-delete-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("repo")).expect("folder");
        for args in [
            &["init", "--quiet", "--initial-branch=main"][..],
            &["config", "user.name", "Test"],
            &["config", "user.email", "test@example.com"],
            &["config", "commit.gpgsign", "false"],
        ] {
            git(&base.join("repo"), args);
        }
        std::fs::write(base.join("repo/a.txt"), "one").expect("writes");
        git(&base.join("repo"), &["add", "--all"]);
        git(
            &base.join("repo"),
            &["commit", "--quiet", "--message=first"],
        );
        let id = app
            .storage
            .add_project("repo".into(), base.join("repo"))
            .await
            .expect("project")
            .id;
        Self { base, id }
    }

    fn folder(&self) -> std::path::PathBuf {
        self.base.join("repo")
    }

    /// A session working in `dir`.
    async fn session(&self, app: &App, dir: std::path::PathBuf) -> SessionId {
        app.manager
            .create(NewSession {
                project_id: self.id.clone(),
                title: "t".into(),
                provider: ProviderId::new("test"),
                model: ModelId::new("m"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: dir,
                branch: None,
            })
            .await
            .expect("session")
            .id
    }

    /// A session in a new worktree of its own.
    async fn worktree_session(&self, app: &App) -> (SessionId, std::path::PathBuf) {
        let path = self.base.join("tree");
        Repository::open(&self.folder())
            .await
            .expect("opens")
            .add_worktree(&path, "task")
            .await
            .expect("worktree");
        (self.session(app, path.clone()).await, path)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git runs");
    assert!(status.success());
}

/// Starts a review and waits until the reviewer was told what to do.
async fn start_review(
    app: &App,
    id: &SessionId,
) -> (
    Agent,
    tokio::task::JoinHandle<Result<Option<Review>, Error>>,
) {
    let index = app.other.agents.lock().expect("lock").len();
    let (manager, id) = (app.manager.clone(), id.clone());
    let review = tokio::spawn(async move {
        let agent = ProviderId::new("other");
        manager.review(&id, &agent, model(Some(Effort::Low))).await
    });
    (app.guest_at(index).await, review)
}

#[tokio::test]
async fn a_guest_reviews_the_changes_without_writing_in_the_chat() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let (id, path) = project.worktree_session(&app).await;
    let agent = ProviderId::new("other");
    let clean = app
        .manager
        .review(&id, &agent, model(Some(Effort::Low)))
        .await;
    assert!(matches!(clean, Err(Error::NothingToReview)));
    let refused = async |agent: &str, effort| {
        let agent = ProviderId::new(agent);
        app.manager.review(&id, &agent, model(effort)).await
    };
    assert!(matches!(refused("test", None).await, Err(Error::OwnAgent)));
    assert!(matches!(
        refused("other", Some(Effort::Max)).await,
        Err(Error::Agent(AgentError::UnsupportedEffort))
    ));
    std::fs::write(path.join("new.txt"), "one\ntwo\n").expect("writes");

    let (guest, review) = start_review(&app, &id).await;
    guest.emit(spent(9)).await;
    assert_eq!(guest.mode, PermissionMode::Plan);
    assert_eq!(guest.effort, Some(Effort::Low));
    let told = guest.prompts.lock().expect("lock")[0].clone();
    assert!(told.contains("### new.txt\n    1 +one\n    2 +two\n"));
    assert_eq!(app.manager.active_sessions(), 1);
    // One at a time.
    let second = app.manager.review(&id, &agent, model(None)).await;
    assert!(matches!(second, Err(Error::Busy)));
    let answer = r#"{"findings": [{"path": "new.txt", "line": 2, "comment": "Typo"}]}"#;
    guest.emit(reply(answer)).await;
    guest.emit(AgentEvent::TurnCompleted).await;

    let found = review.await.expect("joins").expect("reviews");
    let found = found.expect("was not stopped");
    assert_eq!(found.findings.len(), 1);
    assert_eq!(found.findings[0].comment, "Typo");
    assert!(!found.partial);
    assert!(guest.is_stopped());
    assert_eq!(app.manager.active_sessions(), 0);
    assert!(app.history(&id).await.is_empty());

    // Something else than findings is an error, not a clean review.
    let own = ProviderId::new("test");
    let saved = app.storage.save_usage_limits(own, limits(10.0)).await;
    saved.expect("saves");
    let (guest, review) = start_review(&app, &id).await;
    let reported = AgentEvent::Limits {
        limits: limits(50.0),
    };
    guest.emit(reported).await;
    guest.emit(reply("Looks good")).await;
    guest.emit(AgentEvent::TurnCompleted).await;
    let unread = review.await.expect("joins");
    assert!(matches!(unread, Err(Error::UnreadableReview)));
    let reviewed = ("other".to_owned(), 9, Some(TurnResult::Completed));
    assert_eq!(turns(&app).await[0], reviewed);
    // The limits of a reviewer are its own too.
    assert_eq!(
        app.storage.usage_limits().await.expect("reads"),
        stored_limits(10.0, 50.0)
    );
}

#[tokio::test]
async fn a_review_can_be_stopped_and_ends_when_quitting() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let (id, path) = project.worktree_session(&app).await;
    std::fs::write(path.join("new.txt"), "one\n").expect("writes");

    let (guest, review) = start_review(&app, &id).await;
    app.manager.stop_review(&id).await;
    assert!(guest.is_stopped());
    assert_eq!(review.await.expect("joins").expect("stops"), None);

    let (guest, review) = start_review(&app, &id).await;
    app.manager.shutdown().await.expect("shuts down");
    assert!(guest.is_stopped());
    assert_eq!(review.await.expect("joins").expect("stops"), None);
}

#[tokio::test]
async fn deleting_a_session_removes_its_clean_worktree() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let (id, path) = project.worktree_session(&app).await;

    app.manager
        .delete(&id, Removal::Safe)
        .await
        .expect("deletes");

    assert!(!path.exists());
    assert!(app.storage.session(id).await.is_err());
    // The branch and its commits stay.
    let branches = Repository::open(&project.folder())
        .await
        .expect("opens")
        .branches()
        .await
        .expect("branches");
    assert_eq!(branches.len(), 2);
}

#[tokio::test]
async fn a_worktree_with_changes_is_removed_only_after_confirming() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let (id, path) = project.worktree_session(&app).await;
    std::fs::write(path.join("unsaved.txt"), "work").expect("writes");

    let refused = app.manager.delete(&id, Removal::Safe).await;

    assert!(matches!(
        refused,
        Err(Error::Git(kira_git::Error::UncommittedChanges))
    ));
    // Nothing was lost: the file and the session are still there.
    assert!(path.join("unsaved.txt").exists());
    assert!(app.storage.session(id.clone()).await.is_ok());

    app.manager
        .delete(&id, Removal::DiscardChanges)
        .await
        .expect("deletes");
    assert!(!path.exists());
    assert!(app.storage.session(id).await.is_err());
}

#[tokio::test]
async fn deleting_a_session_in_the_project_folder_never_touches_files() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let id = project.session(&app, project.folder()).await;
    std::fs::write(project.folder().join("unsaved.txt"), "work").expect("writes");

    app.manager
        .delete(&id, Removal::DiscardChanges)
        .await
        .expect("deletes");

    assert_eq!(
        std::fs::read_to_string(project.folder().join("unsaved.txt")).expect("kept"),
        "work"
    );
    assert!(project.folder().join("a.txt").exists());
    assert!(app.storage.session(id).await.is_err());
}

#[tokio::test]
async fn deleting_a_session_whose_folder_is_gone_still_works() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let id = project.session(&app, project.base.join("missing")).await;

    app.manager
        .delete(&id, Removal::Safe)
        .await
        .expect("deletes");

    assert!(app.storage.session(id).await.is_err());
}

fn snapshots(dir: &std::path::Path) -> String {
    let output = std::process::Command::new("git")
        .args(["for-each-ref", "refs/kira/"])
        .current_dir(dir)
        .output()
        .expect("git runs");
    String::from_utf8(output.stdout).expect("text")
}

#[tokio::test]
async fn removing_a_project_removes_its_worktrees_and_snapshots() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let (id, path) = project.worktree_session(&app).await;
    let main = project.session(&app, project.folder()).await;
    std::fs::write(project.folder().join("unsaved.txt"), "work").expect("writes");
    for session in [&id, &main] {
        app.manager
            .send(session, Prompt::from("hi"))
            .await
            .expect("sends");
    }
    assert!(!snapshots(&project.folder()).is_empty());

    app.manager
        .remove_project(&project.id, Removal::Safe)
        .await
        .expect("removes");

    assert!(!path.exists());
    assert_eq!(snapshots(&project.folder()), "");
    assert!(app.driver.agent(0).is_stopped() && app.driver.agent(1).is_stopped());
    let left = app.storage.projects().await.expect("lists");
    assert!(left.iter().all(|left| left.id != project.id));
    assert!(app.storage.session(id).await.is_err());
    // The project folder, its unsaved work and the branch stay.
    assert!(project.folder().join("unsaved.txt").exists());
    let repository = Repository::open(&project.folder()).await.expect("opens");
    assert_eq!(repository.branches().await.expect("branches").len(), 2);
}

#[tokio::test]
async fn a_project_with_unsaved_worktrees_is_removed_only_after_confirming() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let (id, dirty) = project.worktree_session(&app).await;
    let clean = project.base.join("clean");
    Repository::open(&project.folder())
        .await
        .expect("opens")
        .add_worktree(&clean, "clean")
        .await
        .expect("worktree");
    project.session(&app, clean.clone()).await;
    app.manager
        .send(&id, Prompt::from("hi"))
        .await
        .expect("sends");
    std::fs::write(dirty.join("unsaved.txt"), "work").expect("writes");

    let refused = app.manager.remove_project(&project.id, Removal::Safe).await;

    assert!(matches!(
        refused,
        Err(Error::Git(kira_git::Error::UncommittedChanges))
    ));
    // Not even the clean worktree is gone, and the agent goes on.
    assert!(clean.exists() && dirty.join("unsaved.txt").exists());
    assert!(!app.driver.agent(0).is_stopped());
    assert!(app.storage.session(id).await.is_ok());

    app.manager
        .remove_project(&project.id, Removal::DiscardChanges)
        .await
        .expect("removes");
    assert!(!clean.exists() && !dirty.exists());
    let left = app.storage.projects().await.expect("lists");
    assert!(left.iter().all(|left| left.id != project.id));
}

#[tokio::test]
async fn all_data_is_deleted_only_if_no_project_has_unsaved_work() {
    let app = App::new().await;
    let clean = Project::new(&app).await;
    let (clean_session, clean_tree) = clean.worktree_session(&app).await;
    let dirty = Project::new(&app).await;
    let (dirty_session, dirty_tree) = dirty.worktree_session(&app).await;
    std::fs::write(dirty_tree.join("unsaved.txt"), "work").expect("writes");
    let turn = Turn {
        provider: ProviderId::new("test"),
        model: ModelId::new("m"),
        usage: Usage::default(),
        duration: None,
        result: Some(TurnResult::Completed),
    };
    let recorded = app.storage.record_turn(clean_session.clone(), turn).await;
    recorded.expect("records");
    let limit = UsageLimit {
        window_minutes: 300,
        used_percent: 10.0,
        resets_at: None,
    };
    let limits = app
        .storage
        .save_usage_limits(ProviderId::new("test"), vec![limit]);
    limits.await.expect("saves");
    let settings = app.storage.settings().await.expect("reads");

    let refused = app.manager.delete_all_data(Removal::Safe).await;

    assert!(matches!(
        refused,
        Err(Error::Git(kira_git::Error::UncommittedChanges))
    ));
    assert!(clean_tree.exists() && dirty_tree.join("unsaved.txt").exists());
    for session in [&clean_session, &dirty_session] {
        assert!(app.storage.session(session.clone()).await.is_ok());
    }
    assert_eq!(app.storage.latest_turns(9).await.expect("reads").len(), 1);

    app.manager
        .delete_all_data(Removal::DiscardChanges)
        .await
        .expect("deletes");

    assert!(!clean_tree.exists() && !dirty_tree.exists());
    assert!(clean.folder().join("a.txt").exists() && dirty.folder().join("a.txt").exists());
    assert!(app.storage.projects().await.expect("lists").is_empty());
    assert!(app.storage.session(clean_session).await.is_err());
    assert!(app.storage.latest_turns(9).await.expect("reads").is_empty());
    assert!(app.storage.usage_limits().await.expect("reads").is_empty());
    assert_eq!(app.storage.settings().await.expect("reads"), settings);
}

#[tokio::test]
async fn a_project_whose_folder_is_gone_can_be_removed() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let (id, path) = project.worktree_session(&app).await;
    std::fs::remove_dir_all(project.folder()).expect("deletes");

    app.manager
        .remove_project(&project.id, Removal::Safe)
        .await
        .expect("removes");

    // Nobody can tell what it holds, so it stays.
    assert!(path.exists());
    assert!(app.storage.session(id).await.is_err());
}

/// Adds a worktree where Kira keeps them, `<root>/<project>/<name>`.
async fn kept_worktree(project: &Project, name: &str) -> std::path::PathBuf {
    let path = project.base.join("worktrees/p1").join(name);
    Repository::open(&project.folder())
        .await
        .expect("opens")
        .add_worktree(&path, name)
        .await
        .expect("worktree");
    path
}

#[tokio::test]
async fn lists_and_removes_only_worktrees_no_session_uses() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let root = project.base.join("worktrees");
    assert!(
        app.manager
            .leftover_worktrees(&root)
            .await
            .expect("no folder yet")
            .is_empty()
    );
    let clean = kept_worktree(&project, "clean").await;
    let dirty = kept_worktree(&project, "dirty").await;
    std::fs::write(dirty.join("unsaved.txt"), "work").expect("writes");
    let used = kept_worktree(&project, "used").await;
    project.session(&app, used.clone()).await;

    let found = app.manager.leftover_worktrees(&root).await.expect("lists");

    let summary: Vec<_> = found
        .iter()
        .map(|tree| (tree.path.clone(), tree.name.as_str(), tree.state))
        .collect();
    assert_eq!(
        summary,
        [
            (clean.clone(), "clean", LeftoverState::Clean),
            (dirty.clone(), "dirty", LeftoverState::Unsaved),
        ]
    );
    assert_eq!(found[0].project.as_deref(), Some("repo"));
    assert!(found[1].size > found[0].size);

    let remove = async |path: &std::path::Path, removal| {
        app.manager
            .remove_leftover_worktree(&root, path, removal)
            .await
    };
    // Neither a session's worktree nor any other folder can be deleted from here.
    for refused in [
        used.as_path(),
        &project.folder(),
        &root.join("p1"),
        &root.join("p1/clean/../../../repo"),
    ] {
        assert!(matches!(
            remove(refused, Removal::DiscardChanges).await,
            Err(Error::NotLeftover)
        ));
    }
    assert!(matches!(
        remove(&dirty, Removal::Safe).await,
        Err(Error::Git(kira_git::Error::UncommittedChanges))
    ));
    assert!(dirty.join("unsaved.txt").exists() && used.exists());

    remove(&clean, Removal::Safe).await.expect("removes");
    remove(&dirty, Removal::DiscardChanges)
        .await
        .expect("removes");
    assert!(!clean.exists() && !dirty.exists() && used.exists());
}

#[tokio::test]
async fn a_worktree_without_its_repository_is_deleted_only_after_confirming() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let root = project.base.join("worktrees");
    let path = kept_worktree(&project, "lost").await;
    std::fs::remove_dir_all(project.folder()).expect("deletes");

    let found = app.manager.leftover_worktrees(&root).await.expect("lists");
    assert_eq!(found[0].state, LeftoverState::Unknown);
    assert_eq!((found[0].name.as_str(), &found[0].project), ("lost", &None));

    let refused = app
        .manager
        .remove_leftover_worktree(&root, &path, Removal::Safe)
        .await;
    assert!(matches!(
        refused,
        Err(Error::Git(kira_git::Error::NotARepository(_)))
    ));
    assert!(path.join("a.txt").exists());

    app.manager
        .remove_leftover_worktree(&root, &path, Removal::DiscardChanges)
        .await
        .expect("deletes");
    // The project's folder goes with its last worktree.
    assert!(!root.join("p1").exists());
}

#[tokio::test]
async fn a_folder_inside_another_repository_is_not_taken_for_its_worktree() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    // The data folder itself may live in a repository, such as one for dotfiles.
    let root = project.folder().join("worktrees");
    let stray = root.join("p1/stray");
    std::fs::create_dir_all(&stray).expect("folder");
    std::fs::write(stray.join("unsaved.txt"), "work").expect("writes");

    let found = app.manager.leftover_worktrees(&root).await.expect("lists");

    assert_eq!(found[0].state, LeftoverState::Unknown);
}

#[tokio::test]
async fn finds_sessions_that_change_the_same_file_in_another_folder() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let open = project.session(&app, project.folder()).await;
    // Its changes cannot be told apart from those of the open one.
    project.session(&app, project.folder()).await;
    let (other, tree) = project.worktree_session(&app).await;
    let overlaps = async || app.manager.overlaps(&open).await.expect("compares");

    std::fs::write(tree.join("a.txt"), "theirs").expect("writes");
    assert_eq!(overlaps().await, []);

    std::fs::write(project.folder().join("a.txt"), "mine").expect("writes");
    let found = overlaps().await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].session, other);
    assert_eq!(found[0].files, ["a.txt"]);

    // A folder deleted by hand is left out.
    std::fs::remove_dir_all(&tree).expect("removes");
    assert_eq!(overlaps().await, []);
}

/// Calls one of Kira's tools as an agent does. `None` if it is refused or nobody listens.
async fn rpc(tools: &ToolServer, method: &str, params: Value) -> Option<Value> {
    let address = tools.url.strip_prefix("http://")?.strip_suffix("/mcp")?;
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {}\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
        tools.token,
        body.len()
    );
    let mut stream = TcpStream::connect(address).await.ok()?;
    stream.write_all(request.as_bytes()).await.ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.ok()?;
    let answer: Value = serde_json::from_str(answer.split_once("\r\n\r\n")?.1).ok()?;
    Some(answer["result"].clone())
}

/// What a tool answers, or why it failed.
async fn call(tools: &ToolServer, name: &str, input: Value) -> Result<Value, String> {
    let params = json!({ "name": name, "arguments": input });
    let result = rpc(tools, "tools/call", params).await.expect("answers");
    let text = result["content"][0]["text"].as_str().expect("text");
    if result["isError"] == true {
        return Err(text.to_owned());
    }
    Ok(serde_json::from_str(text).expect("JSON"))
}

impl App {
    /// The agent of this session, running, and its access to the tools.
    async fn started(&self, id: &SessionId) -> (Agent, ToolServer) {
        let index = self.driver.agents.lock().expect("lock").len();
        self.manager.send(id, "go".into()).await.expect("sends");
        // The other provider offers no models, so the user has to have chosen one.
        self.storage
            .set_guest_model(id.clone(), ProviderId::new("other"), model(None))
            .await
            .expect("chooses");
        let agent = self.driver.agent(index);
        let tools = agent.tools.clone().expect("tools");
        (agent, tools)
    }

    async fn with_tools(&self) -> (SessionId, Agent, ToolServer) {
        let id = self.session().await;
        let (agent, tools) = self.started(&id).await;
        (id, agent, tools)
    }

    /// Gives a task to the other agent. Returns its number and the child.
    async fn give(&self, tools: &ToolServer, input: Value) -> (i64, Agent) {
        let index = self.other.agents.lock().expect("lock").len();
        let started = call(tools, "start_task", input).await.expect("starts");
        assert_eq!(started["state"], "working");
        let id = started["task"].as_i64().expect("number");
        (id, self.guest_at(index).await)
    }

    /// Waits until a task ends.
    async fn ended(&self, session: &SessionId, task: i64) -> TaskRecord {
        eventually(async || {
            let record = self.storage.task(session.clone(), task).await;
            let record = record.expect("stored");
            (record.state != TaskState::Working).then_some(record)
        })
        .await
    }

    /// Waits until the session is shown in this state.
    async fn shown(&self, id: &SessionId, state: SessionState) {
        eventually(async || (self.state(id).await == state).then_some(())).await;
    }
}

/// Tries until there is something.
async fn eventually<T>(mut check: impl AsyncFnMut() -> Option<T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(found) = check().await {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("it happens")
}

/// Waits until an agent has this many messages. Returns the last one.
async fn told(agent: &Agent, count: usize) -> String {
    eventually(async || {
        let prompts = agent.prompts.lock().expect("lock");
        (prompts.len() >= count).then(|| prompts[count - 1].clone())
    })
    .await
}

fn task_for(agent: &str) -> Value {
    json!({ "agent": agent, "title": "Look", "prompt": "look at this" })
}

fn writing_task() -> Value {
    json!({ "agent": "other", "title": "Write", "prompt": "write", "changes_files": true })
}

async fn finish(child: &Agent, text: &str) {
    child.emit(reply(text)).await;
    child.emit(AgentEvent::TurnCompleted).await;
}

#[tokio::test]
async fn children_work_in_parallel_and_their_results_reach_the_parent() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;

    let listed = rpc(&tools, "tools/list", json!({})).await.expect("lists");
    let start = &listed["tools"][0];
    assert_eq!(start["name"], "start_task");
    assert_eq!(start["annotations"]["readOnlyHint"], false);
    // Without it, some agents start a task without asking.
    assert_eq!(start["annotations"]["openWorldHint"], true);
    let agents = &start["inputSchema"]["properties"]["agent"]["enum"];
    assert_eq!(agents, &json!(["other", "test"]));

    let (first, one) = app.give(&tools, task_for("other")).await;
    let (second, two) = app.give(&tools, task_for("other")).await;
    assert_eq!(one.mode, PermissionMode::Plan);
    // It cannot start other agents, and gets only its task.
    assert_eq!(one.tools, None);
    let prompt = told(&one, 1).await;
    assert!(prompt.ends_with("\n\nlook at this") && prompt.contains("Only read"));
    let running = app.manager.subagents(&id);
    assert_eq!(running.len(), 2);
    assert_eq!(running[0].subagent.name, "Look");
    assert_eq!(running[0].subagent.agent, Some(ProviderId::new("other")));

    // The parent ends its turn, and the session goes on while the children work.
    parent.emit(AgentEvent::TurnCompleted).await;
    app.shown(&id, SessionState::Working).await;

    two.emit(spent(5)).await;
    finish(&two, "second result").await;
    let message = told(&parent, 2).await;
    assert!(message.contains(&format!("Task {second} ")) && message.contains("is done"));
    assert!(message.ends_with("second result"));
    parent.emit(AgentEvent::TurnCompleted).await;

    finish(&one, "first result").await;
    assert!(told(&parent, 3).await.ends_with("first result"));
    // It starts a turn with it, also if it got it just as it ended the one before.
    parent.emit(reply("both are done")).await;
    app.shown(&id, SessionState::Working).await;
    parent.emit(AgentEvent::TurnCompleted).await;
    app.shown(&id, SessionState::Done).await;
    assert!(one.is_stopped() && two.is_stopped());
    assert!(app.manager.subagents(&id).is_empty());

    let record = app.ended(&id, first).await;
    assert_eq!(record.state, TaskState::Done);
    assert_eq!(record.result.as_deref(), Some("first result"));
    let read = call(&tools, "read_task", json!({ "task": second })).await;
    assert_eq!(read.expect("reads")["result"], "second result");
    let spent = turns(&app).await;
    assert!(spent.contains(&("other".into(), 5, Some(TurnResult::Completed))));
    // What Kira tells the parent is not a message of the user.
    assert_eq!(app.history(&id).await, ["go", "both are done"]);

    // Another session does not see them.
    let (_, _, others) = app.with_tools().await;
    let hidden = call(&others, "read_task", json!({ "task": first })).await;
    assert!(hidden.is_err());
}

#[tokio::test]
async fn a_child_that_fails_tells_its_parent() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    let (task, child) = app.give(&tools, task_for("other")).await;
    child.emit(reply("so far")).await;
    let message = "broken".into();
    child.emit(AgentEvent::Failed { message }).await;

    let told = told(&parent, 2).await;
    assert!(told.contains("failed") && told.contains("broken") && told.ends_with("so far"));
    let record = app.ended(&id, task).await;
    assert_eq!(record.state, TaskState::Failed);
    assert_eq!(record.result.as_deref(), Some("so far"));
    assert!(record.error.expect("error").contains("broken"));
    assert!(child.is_stopped());
}

#[tokio::test]
async fn a_child_that_ends_without_a_word_is_asked_once_for_its_result() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;

    let (task, child) = app.give(&tools, task_for("other")).await;
    child.emit(AgentEvent::TurnCompleted).await;
    assert!(told(&child, 2).await.contains("without a result"));
    finish(&child, "the result").await;
    assert!(told(&parent, 2).await.ends_with("the result"));
    assert_eq!(app.ended(&id, task).await.state, TaskState::Done);

    // One that only reads has nothing else to give.
    let (task, child) = app.give(&tools, task_for("other")).await;
    child.emit(AgentEvent::TurnCompleted).await;
    told(&child, 2).await;
    child.emit(AgentEvent::TurnCompleted).await;
    assert!(told(&parent, 3).await.contains("without writing a result"));
    assert_eq!(app.ended(&id, task).await.state, TaskState::Failed);
    assert!(child.is_stopped());
}

#[tokio::test]
async fn a_single_child_can_be_stopped() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    let (cancelled, one) = app.give(&tools, task_for("other")).await;
    let (stopped, two) = app.give(&tools, task_for("other")).await;
    let (_, three) = app.give(&tools, task_for("other")).await;

    // By its parent, which already knows.
    let told_state = call(&tools, "cancel_task", json!({ "task": cancelled })).await;
    assert_eq!(told_state.expect("cancels")["state"], "cancelled");
    assert!(one.is_stopped());

    // By the user, so the parent is told.
    let subagent = app.manager.subagents(&id)[0].subagent.id.clone();
    let stop = app.manager.stop_subagent(&id, &subagent);
    stop.await.expect("stops");
    assert!(two.is_stopped());
    assert_eq!(app.ended(&id, stopped).await.state, TaskState::Cancelled);
    assert!(told(&parent, 2).await.contains("stopped by the user"));
    assert_eq!(parent.prompts.lock().expect("lock").len(), 2);
    assert!(!three.is_stopped() && !parent.is_stopped());
    // One that ended is not stopped again.
    app.manager.stop_task(&id, stopped).await;
    let last = app.manager.subagents(&id).len();
    assert_eq!(last, 1);
    let working = app.storage.task_summaries(id.clone(), 0, None).await;
    let third = working.expect("reads")[2].id;
    app.manager.stop_task(&id, third).await;
    assert!(three.is_stopped());
}

#[tokio::test]
async fn refuses_tasks_it_cannot_do() {
    let app = App::new().await;
    let (_, _, tools) = app.with_tools().await;
    for wrong in [
        json!({ "agent": "nobody", "title": "x", "prompt": "x" }),
        json!({ "agent": "other", "title": "x", "prompt": "  " }),
        json!({ "agent": "other", "title": " ", "prompt": "x" }),
        json!({ "agent": "other", "prompt": "x" }),
        json!({ "agent": "other", "title": "x", "prompt": "x", "mode": "ask" }),
        Value::Null,
    ] {
        let refused = call(&tools, "start_task", wrong.clone()).await;
        assert!(refused.is_err(), "{wrong}");
    }
    for task in [json!(99), json!(-1), json!("1")] {
        let input = json!({ "task": task });
        assert!(call(&tools, "read_task", input.clone()).await.is_err());
        assert!(call(&tools, "cancel_task", input).await.is_err());
    }

    for _ in 0..4 {
        app.give(&tools, task_for("other")).await;
    }
    let many = call(&tools, "start_task", task_for("other")).await;
    assert!(many.expect_err("too many").contains("too many"));

    let mut settings = app.storage.settings().await.expect("settings");
    settings.disabled_agents = vec![ProviderId::new("other")];
    app.storage.save_settings(settings).await.expect("saves");
    let disabled = call(&tools, "start_task", task_for("other")).await;
    assert!(disabled.expect_err("off").contains("unknown provider"));
}

#[tokio::test]
async fn stopping_a_session_ends_its_children_and_its_token() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    let (task, child) = app.give(&tools, task_for("other")).await;
    // Also when only the child works.
    parent.emit(AgentEvent::TurnCompleted).await;
    let settings = async || {
        let mode = PermissionMode::Plan;
        let changed = app.manager.set_settings(&id, ModelId::new("m"), mode, None);
        changed.await
    };
    assert!(matches!(settings().await, Err(Error::Busy)));

    app.manager.stop(&id).await.expect("stops");
    assert!(child.is_stopped());
    assert_eq!(app.state(&id).await, SessionState::Done);
    assert_eq!(app.ended(&id, task).await.state, TaskState::Cancelled);
    assert_eq!(rpc(&tools, "ping", json!({})).await, None);
    settings().await.expect("changes");

    // The agent that goes on gets another token, and can still read what happened.
    app.manager.send(&id, "again".into()).await.expect("sends");
    let next = app.driver.agent(1).tools.expect("tools");
    assert_ne!(next.token, tools.token);
    let told = call(&next, "read_task", json!({ "task": task })).await;
    assert_eq!(told.expect("reads")["state"], "cancelled");
}

#[tokio::test]
async fn an_agent_that_exits_takes_its_children_with_it() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    let (task, child) = app.give(&tools, task_for("other")).await;

    // The process ended by itself.
    parent.events.lock().expect("lock").take();
    assert_eq!(app.ended(&id, task).await.state, TaskState::Interrupted);
    app.shown(&id, SessionState::Done).await;
    assert!(child.is_stopped());
    assert_eq!(rpc(&tools, "ping", json!({})).await, None);
}

#[tokio::test]
async fn quitting_ends_the_children_and_the_server() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    let (task, child) = app.give(&tools, task_for("other")).await;
    parent.emit(AgentEvent::TurnCompleted).await;
    assert_eq!(app.manager.active_sessions(), 1);

    app.manager.shutdown().await.expect("shuts down");
    assert!(child.is_stopped() && parent.is_stopped());
    assert_eq!(app.ended(&id, task).await.state, TaskState::Interrupted);
    let address = tools.url.strip_prefix("http://").expect("http");
    let address = address.strip_suffix("/mcp").expect("path");
    // Not at once: a process that another test is starting holds a copy of every open socket for
    // an instant. Nobody answers through it.
    eventually(async || TcpStream::connect(address).await.is_err().then_some(())).await;
}

#[tokio::test]
async fn asks_the_user_only_before_starting_a_task() {
    let mut app = App::new().await;
    let (id, agent, _) = app.with_tools().await;
    for tool in ["read_task", "cancel_task", "start_task"] {
        let mut request = request(tool);
        request.tool = format!("mcp__kira__{tool}");
        agent
            .emit(AgentEvent::PermissionRequested { request })
            .await;
    }
    let waiting = SessionState::Waiting;
    app.wait_for(&id, Change::State { state: waiting }).await;
    let allow = |id| (PermissionId::new(id), PermissionDecision::Allow);
    let answers = agent.answers.lock().expect("lock").clone();
    assert_eq!(answers, [allow("read_task"), allow("cancel_task")]);
    let pending = app.manager.pending_permissions(&id);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].tool, "mcp__kira__start_task");
}

#[tokio::test]
async fn the_approvals_of_children_reach_the_user_in_the_session_of_the_parent() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    let (_, one) = app.give(&tools, task_for("other")).await;
    let (_, two) = app.give(&tools, task_for("other")).await;
    // Two agents can use the same id.
    let ask = async |agent: &Agent| {
        let request = request("1");
        agent
            .emit(AgentEvent::PermissionRequested { request })
            .await;
    };
    ask(&one).await;
    ask(&two).await;
    let pending = eventually(async || {
        let pending = app.manager.pending_permissions(&id);
        (pending.len() == 2).then_some(pending)
    })
    .await;
    let running = app.manager.subagents(&id);
    assert_eq!(pending[0].subagent.as_ref(), Some(&running[0].subagent.id));

    // The end of the parent's turn leaves them waiting.
    parent.emit(AgentEvent::TurnCompleted).await;
    app.shown(&id, SessionState::Waiting).await;
    let respond = async |request: &PermissionRequest, decision| {
        app.manager.respond(&id, &request.id, decision).await
    };
    let always = PermissionDecision::AllowAlways;
    respond(&pending[1], always).await.expect("answers");
    let answered = async |agent: &Agent, count| {
        eventually(async || {
            let answers = agent.answers.lock().expect("lock").clone();
            (answers.len() == count).then_some(answers)
        })
        .await
    };
    let allow = (PermissionId::new("1"), PermissionDecision::Allow);
    assert_eq!(answered(&two, 1).await, [allow]);
    assert!(one.answers.lock().expect("lock").is_empty());
    assert!(respond(&pending[1], always).await.is_err());
    app.shown(&id, SessionState::Waiting).await;
    respond(&pending[0], PermissionDecision::Deny)
        .await
        .expect("answers");
    let deny = (PermissionId::new("1"), PermissionDecision::Deny);
    assert_eq!(answered(&one, 1).await, [deny]);
    app.shown(&id, SessionState::Working).await;

    // Always is for that child only.
    ask(&two).await;
    answered(&two, 2).await;
    ask(&one).await;
    app.shown(&id, SessionState::Waiting).await;
    assert_eq!(app.manager.pending_permissions(&id).len(), 1);
}

#[tokio::test]
async fn a_child_is_denied_what_nobody_answers() {
    let app = App::with_approval_timeout(Duration::from_millis(50)).await;
    let (id, _, tools) = app.with_tools().await;
    let (_, child) = app.give(&tools, task_for("other")).await;
    let request = request("1");
    child
        .emit(AgentEvent::PermissionRequested { request })
        .await;
    let answers = eventually(async || {
        let answers = child.answers.lock().expect("lock").clone();
        (!answers.is_empty()).then_some(answers)
    })
    .await;
    assert_eq!(
        answers,
        [(PermissionId::new("1"), PermissionDecision::Deny)]
    );
    app.shown(&id, SessionState::Working).await;
}

#[tokio::test]
async fn the_questions_of_a_child_reach_the_user() {
    let app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    let (task, child) = app.give(&tools, task_for("other")).await;
    let asked = async |blocking| {
        let question = Question {
            header: None,
            text: "Color?".into(),
            options: Vec::new(),
            multiple: false,
        };
        let request = QuestionRequest {
            id: QuestionId::new("q"),
            subagent: None,
            blocking,
            questions: vec![question],
        };
        child.emit(AgentEvent::QuestionsAsked { request }).await;
        eventually(async || app.manager.pending_questions(&id).pop()).await
    };

    let request = asked(true).await;
    assert!(request.subagent.is_some());
    let answered = app.manager.answer(&id, &request.id, red()).await;
    assert!(answered.expect("answers").is_none());
    let replies = eventually(async || {
        let replies = child.replies.lock().expect("lock").clone();
        (!replies.is_empty()).then_some(replies)
    })
    .await;
    assert_eq!(replies, [(QuestionId::new("q"), red())]);

    // One without a pause keeps the child until it is answered, also after its turn.
    let request = asked(false).await;
    child.emit(AgentEvent::TurnCompleted).await;
    let answered = app.manager.answer(&id, &request.id, red()).await;
    answered.expect("answers");
    assert_eq!(told(&child, 2).await, "Color?\nRed");
    finish(&child, "red it is").await;
    assert_eq!(app.ended(&id, task).await.state, TaskState::Done);
    assert!(told(&parent, 2).await.ends_with("red it is"));
}

#[tokio::test]
async fn children_that_change_files_get_a_worktree_each() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let id = project.session(&app, project.folder()).await;
    let (parent, tools) = app.started(&id).await;
    // Not in the last commit, so the children do not see it.
    std::fs::write(project.folder().join("new.txt"), "mine").expect("writes");

    let (first, one) = app.give(&tools, writing_task()).await;
    let (second, two) = app.give(&tools, writing_task()).await;
    let (third, three) = app.give(&tools, writing_task()).await;
    // It may be named a file by its path in the parent's folder.
    assert!(told(&one, 1).await.contains("your own copy of the project"));
    assert_eq!(one.mode, PermissionMode::Ask);
    assert_ne!(one.dir, two.dir);
    assert!(one.dir.starts_with(&app.worktrees.0) && one.dir.join("a.txt").exists());
    assert!(!one.dir.join("new.txt").exists());

    // One leaves changes, another a commit and the last nothing.
    std::fs::write(one.dir.join("a.txt"), "changed").expect("writes");
    finish(&one, "done").await;
    let message = told(&parent, 2).await;
    assert!(message.contains(&one.dir.display().to_string()));
    assert!(message.contains(&format!("kira/task-{first}")));
    std::fs::write(two.dir.join("b.txt"), "b").expect("writes");
    git(&two.dir, &["add", "--all"]);
    git(&two.dir, &["commit", "--quiet", "--message=b"]);
    finish(&two, "done").await;
    assert!(told(&parent, 3).await.contains("committed on the branch"));
    finish(&three, "done").await;
    assert!(!told(&parent, 4).await.contains("branch"));

    let record = app.ended(&id, first).await;
    assert_eq!(record.worktree.as_ref(), Some(&one.dir));
    assert!(one.dir.exists());
    assert_eq!(app.ended(&id, second).await.worktree, None);
    assert!(!two.dir.exists() && !three.dir.exists());
    let repository = Repository::open(&project.folder()).await.expect("opens");
    let branches = repository.branches().await.expect("reads");
    let has = |task: i64| {
        let name = format!("kira/task-{task}");
        branches.iter().any(|branch| branch.name == name)
    };
    assert!(has(first) && has(second) && !has(third));
    let text = std::fs::read_to_string(project.folder().join("a.txt")).expect("reads");
    assert_eq!(text, "one");

    // It is not offered as one nobody uses, and is only removed after confirming.
    let unused = app.manager.leftover_worktrees(&app.worktrees.0).await;
    assert!(unused.expect("lists").is_empty());
    let refused = app.manager.delete(&id, Removal::Safe).await;
    let changes: Result<(), _> = Err(Error::Git(kira_git::Error::UncommittedChanges));
    assert_eq!(format!("{refused:?}"), format!("{changes:?}"));
    let refused = app.manager.remove_project(&project.id, Removal::Safe).await;
    assert_eq!(format!("{refused:?}"), format!("{changes:?}"));
    assert!(one.dir.join("a.txt").exists());
    let confirmed = Removal::DiscardChanges;
    app.manager.delete(&id, confirmed).await.expect("deletes");
    assert!(!one.dir.exists());
    assert!(project.folder().join("new.txt").exists());
}

#[tokio::test]
async fn stopping_a_child_keeps_its_changes() {
    let app = App::new().await;
    let project = Project::new(&app).await;
    let id = project.session(&app, project.folder()).await;
    let (_, tools) = app.started(&id).await;
    let (task, child) = app.give(&tools, writing_task()).await;
    std::fs::write(child.dir.join("a.txt"), "half").expect("writes");
    app.manager.shutdown().await.expect("shuts down");
    let record = app.ended(&id, task).await;
    assert_eq!(record.state, TaskState::Interrupted);
    let kept = record.worktree.expect("kept").join("a.txt");
    assert_eq!(std::fs::read_to_string(kept).expect("reads"), "half");
}

#[tokio::test]
async fn without_git_only_one_child_changes_files() {
    let app = App::new().await;
    let base = &app.worktrees.0;
    std::fs::create_dir_all(base).expect("folder");
    let project = app.storage.add_project("plain".into(), base.clone()).await;
    let new = NewSession {
        project_id: project.expect("project").id,
        title: "t".into(),
        provider: ProviderId::new("test"),
        model: ModelId::new("m"),
        permission_mode: PermissionMode::Ask,
        effort: None,
        working_dir: base.clone(),
        branch: None,
    };
    let id = app.manager.create(new).await.expect("session").id;
    let (_, tools) = app.started(&id).await;
    let (_, child) = app.give(&tools, writing_task()).await;
    assert_eq!(&child.dir, base);
    let second = call(&tools, "start_task", writing_task()).await;
    assert!(
        second
            .expect_err("refused")
            .contains("not a git repository")
    );
    app.give(&tools, task_for("other")).await;
}

#[tokio::test]
async fn in_plan_mode_tasks_only_read() {
    let app = App::new().await;
    let id = app.session().await;
    let plan = PermissionMode::Plan;
    let changed = app.manager.set_settings(&id, ModelId::new("m"), plan, None);
    changed.await.expect("changes");
    let (_, tools) = app.started(&id).await;
    let refused = call(&tools, "start_task", writing_task()).await;
    assert!(refused.expect_err("refused").contains("only read"));
    let (_, child) = app.give(&tools, task_for("other")).await;
    assert_eq!(child.mode, plan);
}

impl App {
    /// Sends a message that mentions these agents.
    async fn mention(&self, id: &SessionId, text: &str, agents: &[&str]) -> Result<i64, Error> {
        let agents: Vec<_> = agents.iter().copied().map(ProviderId::new).collect();
        let sent = self.manager.send_mentioning(id, text.into(), &agents);
        sent.await
    }

    /// The agents each message mentions that were given no task, as the history has them.
    async fn not_started(&self, id: &SessionId) -> Vec<Vec<ProviderId>> {
        let page = self.storage.messages(id.clone(), None, 0).await;
        let items = page.expect("history").items.into_iter();
        items.map(|stored| stored.not_started).collect()
    }
}

#[tokio::test]
async fn a_message_with_mentions_goes_whole_to_the_agent_of_the_session() {
    let mut app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    parent.emit(AgentEvent::TurnCompleted).await;
    app.shown(&id, SessionState::Done).await;

    let text = "@test do this and @other do that";
    let sent = app.mention(&id, text, &["test", "other", "test"]).await;
    let sent = sent.expect("sends");
    let prompt = told(&parent, 2).await;
    assert!(prompt.starts_with(text) && prompt.contains("`@test`, `@other` mean"));
    // What Kira adds is not part of the conversation.
    assert_eq!(app.history(&id).await, ["go", text]);
    assert!(app.other.agents.lock().expect("lock").is_empty());

    // Also one like itself is another agent.
    let own = call(&tools, "start_task", task_for("test")).await;
    let own = own.expect("starts")["task"].as_i64().expect("number");
    let child = eventually(async || app.driver.agents.lock().expect("lock").get(1).cloned()).await;
    told(&child, 1).await;
    let started = app.storage.task_summaries(id.clone(), sent, None).await;
    let started = started.expect("reads").remove(0);
    assert_eq!((started.id, started.message_id), (own, sent));
    app.wait_for(
        &id,
        Change::Task {
            task: started.clone(),
        },
    )
    .await;

    // What it wrote can be read while it works.
    let manager = app.manager.clone();
    let read = async || manager.task_text(&id, own).await.expect("reads");
    assert_eq!(read().await, None);
    let text = "so far".into();
    child.emit(AgentEvent::TextDelta { text }).await;
    eventually(async || (read().await.as_deref() == Some("so far")).then_some(())).await;

    // The turn ends, but the agent goes on with the result and may start the other one then.
    parent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, event(AgentEvent::TurnCompleted)).await;
    finish(&child, "result").await;
    told(&parent, 3).await;
    assert_eq!(app.not_started(&id).await, [[], []]);
    let ended = Change::Task {
        task: TaskSummary {
            state: TaskState::Done,
            ..started
        },
    };
    app.wait_for(&id, ended).await;
    assert_eq!(read().await.as_deref(), Some("result"));
    let (_, other) = app.give(&tools, task_for("other")).await;
    finish(&other, "that").await;
    told(&parent, 4).await;
    parent.emit(AgentEvent::TurnCompleted).await;
    app.shown(&id, SessionState::Done).await;
    assert_eq!(app.not_started(&id).await, [[], []]);
}

#[tokio::test]
async fn tells_about_a_mentioned_agent_that_was_not_started() {
    let mut app = App::new().await;
    let (id, parent, tools) = app.with_tools().await;
    // It waits for the turn in progress, like any other message.
    let sent = app.mention(&id, "@test and @other", &["test", "other"]);
    let sent = sent.await.expect("sends");
    let (_, child) = app.give(&tools, task_for("other")).await;
    finish(&child, "done").await;
    told(&parent, 3).await;
    eventually(async || app.manager.subagents(&id).is_empty().then_some(())).await;
    // Another turn follows, so it may still start it.
    parent.emit(AgentEvent::TurnFollows).await;
    parent.emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, event(AgentEvent::TurnCompleted)).await;
    assert_eq!(app.not_started(&id).await, [[], []]);

    parent.emit(AgentEvent::TurnCompleted).await;
    let missing = vec![ProviderId::new("test")];
    let told = Change::NotStarted {
        message_id: sent,
        agents: missing.clone(),
    };
    app.wait_for(&id, told).await;
    assert_eq!(app.not_started(&id).await, [vec![], missing.clone()]);

    // It is told once, and not when the user stopped the session.
    app.shown(&id, SessionState::Done).await;
    app.mention(&id, "@test", &["test"]).await.expect("sends");
    app.manager.stop(&id).await.expect("stops");
    app.manager.send(&id, "go on".into()).await.expect("sends");
    app.driver.agent(1).emit(AgentEvent::TurnCompleted).await;
    app.wait_for(&id, event(AgentEvent::TurnCompleted)).await;
    let all = app.not_started(&id).await;
    assert_eq!(all, [vec![], missing, vec![], vec![]]);
}

#[tokio::test]
async fn refuses_to_mention_an_agent_that_cannot_do_tasks() {
    let app = App::new().await;
    let id = app.session().await;
    let unknown = app.mention(&id, "@nobody", &["nobody"]).await;
    assert!(matches!(unknown, Err(Error::UnknownProvider(_))));
    let mut settings = app.storage.settings().await.expect("settings");
    settings.disabled_agents = vec![ProviderId::new("other")];
    app.storage.save_settings(settings).await.expect("saves");
    let disabled = app.mention(&id, "@other", &["other"]).await;
    assert!(matches!(disabled, Err(Error::UnknownProvider(_))));
    // Nothing was sent.
    assert!(app.history(&id).await.is_empty());
    assert!(app.driver.agents.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn an_agent_without_the_tools_gets_no_mentions() {
    let driver = Arc::new(TestDriver {
        id: "test",
        tools: false,
        agents: Mutex::default(),
        limits: Mutex::default(),
        title: Mutex::default(),
        titled: Mutex::default(),
        title_gate: Semaphore::new(0),
    });
    let mut app = App::new().await;
    let drivers: Vec<Arc<dyn AgentDriver>> = vec![driver, app.other.clone()];
    app.manager = SessionManager::new(app.storage.clone(), drivers, app.worktrees.0.clone());
    let id = app.session().await;
    let refused = app.mention(&id, "@other", &["other"]).await;
    assert!(matches!(refused, Err(Error::NoTools)));
    app.manager.send(&id, "hi".into()).await.expect("sends");
}

#[tokio::test]
async fn a_task_uses_the_model_chosen_for_its_agent() {
    let app = App::new().await;
    let id = app.session().await;
    app.manager.send(&id, "go".into()).await.expect("sends");
    let tools = app.driver.agent(0).tools.expect("tools");
    let other = ProviderId::new("other");
    let used = async || {
        let (task, _) = app.give(&tools, task_for("other")).await;
        let task = app.storage.task(id.clone(), task).await.expect("stored");
        (task.task.model.to_string(), task.task.effort)
    };
    let choice = |name: &str| AgentModel {
        model: ModelId::new(name),
        effort: Some(Effort::High),
    };

    // From the least to the most specific choice.
    let mut settings = app.storage.settings().await.expect("settings");
    settings.session_provider = Some(other.clone());
    settings.session_model = Some(ModelId::new("new sessions"));
    let saved = app.storage.save_settings(settings.clone()).await;
    saved.expect("saves");
    assert_eq!(used().await, ("new sessions".into(), None));
    settings.agent_models = [(other.clone(), choice("settings"))].into();
    app.storage.save_settings(settings).await.expect("saves");
    assert_eq!(used().await, ("settings".into(), Some(Effort::High)));
    let chosen = app
        .storage
        .set_guest_model(id.clone(), other, choice("here"));
    chosen.await.expect("saves");
    assert_eq!(used().await, ("here".into(), Some(Effort::High)));
}

#[tokio::test]
async fn reads_the_limits_of_an_account_once_in_a_while() {
    let own = TestDriver::new("test");
    let other = TestDriver::new("other");
    *own.limits.lock().expect("lock") = vec![limits(99.0), limits(20.0)];
    let storage = Storage::open_in_memory().await.expect("opens");
    let drivers: Vec<Arc<dyn AgentDriver>> = vec![own.clone(), other];
    let manager = SessionManager::new(storage.clone(), drivers, std::env::temp_dir());
    let [own_id, other_id] = ["test", "other"].map(ProviderId::new);
    let saved = storage.save_usage_limits(other_id.clone(), limits(50.0));
    saved.await.expect("saves");

    // The second time is too soon.
    for _ in 0..2 {
        let refreshed = manager.refresh_usage_limits(&own_id).await;
        refreshed.expect("reads");
    }
    assert_eq!(own.limits.lock().expect("lock").len(), 1);

    // Without an answer, what was saved is not shown as if it were true.
    assert!(manager.refresh_usage_limits(&other_id).await.is_err());
    let stored = storage.usage_limits().await.expect("reads");
    assert_eq!(stored[0].limits[0].resets_at, Some(0));
    assert_eq!(stored[1], stored_limits(20.0, 50.0)[1]);
}

#[tokio::test]
async fn a_new_session_gets_the_title_its_agent_writes() {
    let mut app = App::new().await;
    let id = app.session().await;
    let title = async || app.storage.session(id.clone()).await.expect("reads").title;
    let first = title().await;
    app.driver.title_gate.add_permits(1);

    // Without an answer the title stays.
    assert!(app.manager.generate_title(&id, "fix it").await.is_err());
    assert_eq!(title().await, first);
    *app.driver.title.lock().expect("lock") = Some(" \n");
    let empty = app.manager.generate_title(&id, "fix it").await;
    empty.expect("ignores it");
    assert_eq!(title().await, first);

    *app.driver.title.lock().expect("lock") = Some("\n Fix the login \nmore");
    let long = "ñ".repeat(5000);
    let written = app.manager.generate_title(&id, &long).await;
    written.expect("writes");
    assert_eq!(title().await, "Fix the login");
    let asked = app.driver.titled.lock().expect("lock").pop();
    assert_eq!(asked.expect("asked").chars().count(), 2000);
    while app.updates.recv().await.expect("updates").change != Change::Title {}
    // It is not part of the conversation.
    assert!(app.history(&id).await.is_empty());
}

#[tokio::test]
async fn a_title_the_user_chose_is_never_replaced() {
    let app = App::new().await;
    let id = app.session().await;
    *app.driver.title.lock().expect("lock") = Some("Written");
    let rename = async {
        while app.driver.titled.lock().expect("lock").is_empty() {
            tokio::task::yield_now().await;
        }
        let renamed = app.storage.rename_session(id.clone(), "Mine".into());
        renamed.await.expect("renames");
        app.driver.title_gate.add_permits(1);
    };
    let (written, ()) = tokio::join!(app.manager.generate_title(&id, "fix it"), rename);
    written.expect("ends");
    let session = app.storage.session(id).await.expect("reads");
    assert_eq!(session.title, "Mine");
}

#[tokio::test]
async fn asks_for_no_title_without_need_or_permission() {
    let app = App::new().await;
    let id = app.session().await;
    for message in ["", " \n", "/review 12"] {
        let ignored = app.manager.generate_title(&id, message).await;
        ignored.expect("ignores it");
    }
    let mut settings = app.storage.settings().await.expect("settings");
    settings.generate_titles = false;
    app.storage.save_settings(settings).await.expect("saves");
    let off = app.manager.generate_title(&id, "fix it").await;
    off.expect("ignores it");
    assert!(app.driver.titled.lock().expect("lock").is_empty());
}
