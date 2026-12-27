//! Translates the CLI's notifications into provider-agnostic events.
//!
//! A session is a thread, and each of its subagents is another one in the same process. Only the
//! session's own thread is conversation; from the others Kira takes what they ask and use.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use kira_core::{
    AgentEvent, Message, PermissionMode, Question, QuestionId, QuestionOption, QuestionRequest,
    ResumeToken, Role, Subagent, SubagentId, ToolCallId, Usage, UsageLimit,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    approval::{Approvals, Pending, Verdict},
    item::{self, AskedQuestion, FileChange, Folder, Input, Item},
};

/// What every message Kira sends is named, before its id.
const PROMPT: &str = "kira-";

/// The name the CLI knows a message by, which it repeats when the agent reads it.
pub(crate) fn prompt_name(id: i64) -> String {
    format!("{PROMPT}{id}")
}

/// What a line leads to.
#[derive(Debug, PartialEq)]
pub(crate) enum Output {
    Event(AgentEvent),
    /// A message for the CLI.
    Reply(Value),
}

/// The turn each thread is in, shared with whoever interrupts it.
#[derive(Clone, Default)]
pub(crate) struct Turns(Arc<Mutex<HashMap<String, String>>>);

impl Turns {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn of(&self, thread: &str) -> Option<String> {
        self.lock().get(thread).cloned()
    }
}

#[derive(Deserialize)]
struct Line<T> {
    params: T,
}

fn params<T: DeserializeOwned>(line: &[u8]) -> Option<T> {
    let line: Line<T> = serde_json::from_slice(line).ok()?;
    Some(line.params)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemParams {
    thread_id: String,
    item: Item,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeltaParams {
    thread_id: String,
    #[serde(default)]
    delta: String,
    #[serde(default)]
    summary_index: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TurnParams {
    thread_id: String,
    turn: Turn,
}

#[derive(Deserialize)]
struct Turn {
    id: String,
    status: String,
    error: Option<TurnError>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TurnError {
    message: String,
    /// A name, or an object for the kinds that carry data.
    codex_error_info: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorParams {
    thread_id: String,
    error: TurnError,
    will_retry: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenParams {
    thread_id: String,
    turn_id: String,
    token_usage: TokenUsage,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenUsage {
    total: Tokens,
    last: Tokens,
    model_context_window: Option<u64>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Tokens {
    total_tokens: u64,
    /// Includes the cached ones.
    input_tokens: u64,
    cached_input_tokens: u64,
    output_tokens: u64,
}

impl Tokens {
    /// The total before the `last` request.
    fn without(self, last: Self) -> Self {
        Self {
            total_tokens: self.total_tokens.saturating_sub(last.total_tokens),
            input_tokens: self.input_tokens.saturating_sub(last.input_tokens),
            cached_input_tokens: self
                .cached_input_tokens
                .saturating_sub(last.cached_input_tokens),
            output_tokens: self.output_tokens.saturating_sub(last.output_tokens),
        }
    }

    fn since(self, earlier: Self) -> Usage {
        let cached = self
            .cached_input_tokens
            .saturating_sub(earlier.cached_input_tokens);
        Usage {
            input_tokens: self
                .input_tokens
                .saturating_sub(earlier.input_tokens)
                .saturating_sub(cached),
            output_tokens: self.output_tokens.saturating_sub(earlier.output_tokens),
            cached_input_tokens: cached,
            cost_usd: None,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LimitParams {
    rate_limits: RateLimits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RateLimits {
    /// Some models have limits of their own, which are not the account's.
    limit_id: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    used_percent: f64,
    window_duration_mins: Option<u32>,
    /// Seconds since the Unix epoch.
    resets_at: Option<i64>,
}

impl Window {
    /// `None` if the CLI does not say how long it is.
    fn limit(&self) -> Option<UsageLimit> {
        Some(UsageLimit {
            window_minutes: self.window_duration_mins?,
            used_percent: self.used_percent,
            resets_at: self.resets_at.map(|seconds| seconds.saturating_mul(1000)),
        })
    }
}

impl LimitParams {
    /// Every window of a whole answer. An update may bring only one, so a session goes through
    /// [`Parser::limits`].
    pub(crate) fn limits(&self) -> Vec<UsageLimit> {
        let RateLimits {
            primary, secondary, ..
        } = &self.rate_limits;
        [primary, secondary]
            .into_iter()
            .flatten()
            .filter_map(Window::limit)
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resolved {
    request_id: Value,
}

/// A message of the agent, unless it is empty.
fn said(text: String) -> Vec<AgentEvent> {
    if text.is_empty() {
        return Vec::new();
    }
    let role = Role::Assistant;
    vec![AgentEvent::Message {
        message: Message { role, text },
    }]
}

/// Questions that came in the message `id`.
fn questions(id: String, asked: Vec<AskedQuestion>) -> QuestionRequest {
    let questions = asked.into_iter().map(|question| {
        let options = question.options.unwrap_or_default().into_iter();
        Question {
            header: None,
            text: question.title,
            options: options
                .map(|label| QuestionOption {
                    label,
                    description: None,
                })
                .collect(),
            multiple: false,
        }
    });
    QuestionRequest {
        id: QuestionId::new(id),
        subagent: None,
        blocking: false,
        questions: questions.collect(),
    }
}

struct Agent {
    name: String,
    running: bool,
}

/// State needed across the lines of one session.
pub(crate) struct Parser {
    thread: String,
    started: bool,
    turns: Turns,
    approvals: Approvals,
    agents: HashMap<String, Agent>,
    /// Files of the changes in progress: the request to approve one does not repeat them.
    changes: HashMap<String, Vec<FileChange>>,
    /// Running total of each thread when it was last counted.
    totals: HashMap<String, Tokens>,
    /// Used and not reported yet.
    used: Usage,
    context_window: Option<u64>,
    /// The account's two windows. An update may bring only one.
    limits: [Option<Window>; 2],
}

impl Parser {
    /// For a session in `folder`.
    ///
    /// # Errors
    ///
    /// Fails if the folder does not exist.
    pub(crate) fn new(mode: PermissionMode, folder: PathBuf) -> std::io::Result<Self> {
        Ok(Self {
            thread: String::new(),
            started: false,
            turns: Turns::default(),
            approvals: Approvals {
                mode,
                folder: Folder::new(folder)?,
                pending: Pending::default(),
            },
            agents: HashMap::new(),
            changes: HashMap::new(),
            totals: HashMap::new(),
            used: Usage::default(),
            context_window: None,
            limits: [None; 2],
        })
    }

    pub(crate) fn pending(&self) -> Pending {
        self.approvals.pending.clone()
    }

    pub(crate) fn turns(&self) -> Turns {
        self.turns.clone()
    }

    /// The session's own thread, once the CLI opens it.
    pub(crate) fn set_thread(&mut self, thread: &str) {
        thread.clone_into(&mut self.thread);
    }

    /// Returns what a notification or, if it has an `id`, a request leads to; often nothing.
    pub(crate) fn parse(&mut self, method: &str, id: Option<Value>, line: &[u8]) -> Vec<Output> {
        if let Some(id) = id {
            let Self {
                approvals,
                changes,
                thread,
                ..
            } = self;
            let params = params(line).unwrap_or_default();
            let files = |item: &str| changes.get(item).map(Vec::as_slice);
            return vec![match approvals.decide(method, id, params, thread, files) {
                Verdict::Ask(request) => Output::Event(AgentEvent::PermissionRequested { request }),
                Verdict::Question(request) => Output::Event(AgentEvent::QuestionsAsked { request }),
                Verdict::Answer(reply) => Output::Reply(reply),
            }];
        }
        self.notified(method, line)
            .unwrap_or_default()
            .into_iter()
            .map(Output::Event)
            .collect()
    }

    fn notified(&mut self, method: &str, line: &[u8]) -> Option<Vec<AgentEvent>> {
        Some(match method {
            "item/agentMessage/delta" => {
                let text = self.own_delta(line)?.delta;
                vec![AgentEvent::TextDelta { text }]
            }
            "item/reasoning/summaryTextDelta" => {
                let text = self.own_delta(line)?.delta;
                vec![AgentEvent::ReasoningDelta { text }]
            }
            // Separates the parts, as the finished block does.
            "item/reasoning/summaryPartAdded" if self.own_delta(line)?.summary_index > 0 => {
                let text = "\n\n".to_owned();
                vec![AgentEvent::ReasoningDelta { text }]
            }
            "item/started" => self.item_started(params(line)?),
            "item/completed" => self.item_completed(params(line)?),
            "turn/started" => self.turn_started(params(line)?),
            "turn/completed" => self.turn_completed(params(line)?),
            "error" => self.error(params(line)?)?,
            "thread/tokenUsage/updated" => self.tokens(params(line)?),
            "account/rateLimits/updated" => self.limits(params(line)?)?,
            "serverRequest/resolved" => {
                let Resolved { request_id } = params(line)?;
                vec![self.approvals.pending.withdraw(&request_id)?]
            }
            _ => return None,
        })
    }

    fn own_delta(&self, line: &[u8]) -> Option<DeltaParams> {
        params::<DeltaParams>(line).filter(|delta| delta.thread_id == self.thread)
    }

    fn item_started(&mut self, ItemParams { thread_id, item }: ItemParams) -> Vec<AgentEvent> {
        if let Item::FileChange { id, changes, .. } = &item {
            self.changes.insert(id.clone(), changes.clone());
        }
        if let Item::SubAgentActivity {
            kind,
            agent_thread_id,
            agent_path,
        } = item
        {
            return self.agent_activity(&kind, agent_thread_id, &agent_path);
        }
        if thread_id != self.thread {
            return Vec::new();
        }
        if let Item::UserMessage {
            id,
            client_id,
            content,
        } = item
        {
            return self.message_read(&id, client_id, content);
        }
        item::started(&item, &self.approvals.folder)
            .into_iter()
            .collect()
    }

    /// The agent read a message of the user.
    fn message_read(
        &mut self,
        item: &str,
        name: Option<String>,
        content: Vec<Input>,
    ) -> Vec<AgentEvent> {
        let mut events = Vec::new();
        // The CLI saves the conversation with its first message: only then can it be resumed.
        if !self.started {
            self.started = true;
            events.push(AgentEvent::Started {
                resume_token: Some(ResumeToken::new(&self.thread)),
            });
        }
        let id = name.and_then(|name| name.strip_prefix(PROMPT)?.parse().ok());
        events.extend(id.map(|id| AgentEvent::PromptsRead { ids: vec![id] }));
        // A skill the user called comes with the message, so no tool call shows it.
        for input in content {
            if let Input::Skill { name } = input {
                let id = ToolCallId::new(format!("{item}:{name}"));
                events.push(AgentEvent::ToolStarted {
                    id: id.clone(),
                    name: "Skill".to_owned(),
                    kind: item::skill_kind(&name),
                    summary: name,
                });
                events.push(AgentEvent::ToolFinished { id, success: true });
            }
        }
        events
    }

    fn item_completed(&mut self, ItemParams { thread_id, item }: ItemParams) -> Vec<AgentEvent> {
        if let Item::FileChange { id, .. } = &item {
            self.changes.remove(id);
        }
        if thread_id != self.thread {
            return Vec::new();
        }
        match item {
            Item::AgentMessage {
                id,
                text,
                questions: Some(asked),
            } if !asked.is_empty() => {
                let request = questions(id, asked);
                // The text repeats the questions, and keeps them in the history.
                let mut events = said(text);
                events.push(AgentEvent::QuestionsAsked { request });
                events
            }
            Item::AgentMessage { text, .. } | Item::Plan { text } => said(text),
            Item::Reasoning { summary, content } => {
                let parts = if summary.is_empty() { content } else { summary };
                let text = parts.join("\n\n");
                if text.is_empty() {
                    return Vec::new();
                }
                vec![AgentEvent::Reasoning { text }]
            }
            item => item::finished(item),
        }
    }

    fn agent_activity(&mut self, kind: &str, id: String, path: &str) -> Vec<AgentEvent> {
        if kind == "started" {
            let name = path.rsplit('/').next().unwrap_or(path).replace('_', " ");
            self.agents.entry(id.clone()).or_insert(Agent {
                name,
                running: false,
            });
            self.set_running(&id, true)
        } else if matches!(kind, "completed" | "interrupted") {
            self.set_running(&id, false)
        } else {
            Vec::new()
        }
    }

    /// Reports a subagent that starts or stops working, once. One that finished may get more
    /// work later.
    fn set_running(&mut self, id: &str, running: bool) -> Vec<AgentEvent> {
        let Some(agent) = self.agents.get_mut(id) else {
            return Vec::new();
        };
        if agent.running == running {
            return Vec::new();
        }
        agent.running = running;
        let id = SubagentId::new(id);
        vec![if running {
            AgentEvent::SubagentStarted {
                subagent: Subagent {
                    id,
                    name: agent.name.clone(),
                    agent: None,
                },
            }
        } else {
            AgentEvent::SubagentFinished { id }
        }]
    }

    fn turn_started(&mut self, TurnParams { thread_id, turn }: TurnParams) -> Vec<AgentEvent> {
        let events = self.set_running(&thread_id, true);
        self.turns.lock().insert(thread_id, turn.id);
        events
    }

    fn turn_completed(&mut self, TurnParams { thread_id, turn }: TurnParams) -> Vec<AgentEvent> {
        self.turns.lock().remove(&thread_id);
        if thread_id != self.thread {
            return self.set_running(&thread_id, false);
        }
        let mut events = Vec::with_capacity(2);
        let usage = std::mem::take(&mut self.used);
        if usage != Usage::default() {
            events.push(AgentEvent::Usage {
                usage,
                context_window: self.context_window,
            });
        }
        events.push(if turn.status == "failed" {
            let message = match turn.error {
                Some(error) if error.codex_error_info == Some("unauthorized".into()) => {
                    "Not signed in to Codex. Sign in with the `codex login` command.".to_owned()
                }
                Some(error) => error.message,
                None => "The agent stopped".to_owned(),
            };
            AgentEvent::Failed { message }
        } else {
            AgentEvent::TurnCompleted
        });
        events
    }

    /// An error that ends the turn comes again when it ends.
    fn error(&self, params: ErrorParams) -> Option<Vec<AgentEvent>> {
        let retries = params.will_retry && params.thread_id == self.thread;
        let reason = Some(params.error.message);
        retries.then(|| vec![AgentEvent::Retrying { reason }])
    }

    fn tokens(&mut self, params: TokenParams) -> Vec<AgentEvent> {
        let TokenUsage {
            total,
            last,
            model_context_window,
        } = params.token_usage;
        let earlier = self.totals.insert(params.thread_id.clone(), total);
        // A resumed thread first repeats its total, of a turn that is not running: Kira already
        // counted it.
        if self.turns.of(&params.thread_id).as_ref() == Some(&params.turn_id) {
            let earlier = earlier.unwrap_or_else(|| total.without(last));
            self.used.add(total.since(earlier));
        }
        if params.thread_id != self.thread || last.total_tokens == 0 {
            return Vec::new();
        }
        self.context_window = model_context_window.or(self.context_window);
        vec![AgentEvent::ContextSize {
            tokens: last.total_tokens,
        }]
    }

    /// The account's limits, from a notification or from asking for them.
    pub(crate) fn limits(&mut self, params: LimitParams) -> Option<Vec<AgentEvent>> {
        let RateLimits {
            limit_id,
            primary,
            secondary,
        } = params.rate_limits;
        if limit_id.is_some_and(|id| id != "codex") {
            return None;
        }
        for (known, new) in self.limits.iter_mut().zip([primary, secondary]) {
            *known = new.or(*known);
        }
        let limits: Vec<_> = self
            .limits
            .iter()
            .flatten()
            .filter_map(Window::limit)
            .collect();
        (!limits.is_empty()).then(|| vec![AgentEvent::Limits { limits }])
    }
}

#[cfg(test)]
mod tests {
    use kira_core::{PermissionDecision, ToolKind};
    use serde_json::json;

    use super::*;

    fn parser() -> Parser {
        let mut parser = Parser::new(PermissionMode::Ask, "/".into()).expect("folder");
        parser.set_thread("main");
        parser
    }

    fn notify(parser: &mut Parser, method: &str, params: Value) -> Vec<AgentEvent> {
        let line = json!({ "method": method, "params": params }).to_string();
        let outputs = parser.parse(method, None, line.as_bytes()).into_iter();
        outputs
            .map(|output| match output {
                Output::Event(event) => event,
                Output::Reply(reply) => panic!("unexpected reply {reply}"),
            })
            .collect()
    }

    fn item(parser: &mut Parser, state: &str, thread: &str, item: Value) -> Vec<AgentEvent> {
        let params = json!({ "threadId": thread, "turnId": "t1", "item": item });
        notify(parser, &format!("item/{state}"), params)
    }

    fn turn(parser: &mut Parser, state: &str, thread: &str, turn: Value) -> Vec<AgentEvent> {
        let params = json!({ "threadId": thread, "turn": turn });
        notify(parser, &format!("turn/{state}"), params)
    }

    fn begin(parser: &mut Parser, thread: &str, id: &str) -> Vec<AgentEvent> {
        turn(
            parser,
            "started",
            thread,
            json!({ "id": id, "status": "inProgress" }),
        )
    }

    fn end(parser: &mut Parser, thread: &str, id: &str) -> Vec<AgentEvent> {
        turn(
            parser,
            "completed",
            thread,
            json!({ "id": id, "status": "completed" }),
        )
    }

    /// Tokens as `[input, cached, output]`.
    fn tokens(
        parser: &mut Parser,
        thread: &str,
        turn: &str,
        total: [u64; 3],
        last: [u64; 3],
    ) -> Vec<AgentEvent> {
        let count = |[input, cached, output]: [u64; 3]| {
            json!({
                "totalTokens": input + output, "inputTokens": input,
                "cachedInputTokens": cached, "outputTokens": output,
            })
        };
        let usage = json!({
            "total": count(total), "last": count(last), "modelContextWindow": 258_400,
        });
        let params = json!({ "threadId": thread, "turnId": turn, "tokenUsage": usage });
        notify(parser, "thread/tokenUsage/updated", params)
    }

    fn usage(input: u64, cached: u64, output: u64) -> AgentEvent {
        AgentEvent::Usage {
            usage: Usage {
                input_tokens: input,
                cached_input_tokens: cached,
                output_tokens: output,
                cost_usd: None,
            },
            context_window: Some(258_400),
        }
    }

    #[test]
    fn a_conversation_can_be_resumed_once_its_first_message_is_read() {
        let mut parser = parser();
        assert_eq!(begin(&mut parser, "main", "t1"), []);

        let message = |id: &str, name: &str| {
            json!({ "type": "userMessage", "id": id, "clientId": name, "content": [
                { "type": "text", "text": "hi" },
            ]})
        };
        assert_eq!(
            item(
                &mut parser,
                "started",
                "main",
                message("i1", &prompt_name(7))
            ),
            [
                AgentEvent::Started {
                    resume_token: Some(ResumeToken::new("main"))
                },
                AgentEvent::PromptsRead { ids: vec![7] },
            ]
        );
        assert_eq!(
            item(
                &mut parser,
                "started",
                "main",
                message("i2", &prompt_name(8))
            ),
            [AgentEvent::PromptsRead { ids: vec![8] }]
        );
    }

    #[test]
    fn reads_text_reasoning_and_messages_of_the_session_only() {
        let mut parser = parser();
        let delta = |thread: &str| json!({ "threadId": thread, "delta": "Hel" });
        let method = "item/agentMessage/delta";
        assert_eq!(
            notify(&mut parser, method, delta("main")),
            [AgentEvent::TextDelta { text: "Hel".into() }]
        );
        assert_eq!(notify(&mut parser, method, delta("child")), []);

        let reasoning = json!({ "type": "reasoning", "summary": ["One", "Two"], "content": [] });
        assert_eq!(
            item(&mut parser, "completed", "main", reasoning),
            [AgentEvent::Reasoning {
                text: "One\n\nTwo".into()
            }]
        );
        let message = json!({ "type": "agentMessage", "text": "Hello" });
        assert!(matches!(
            item(&mut parser, "completed", "main", message.clone()).as_slice(),
            [AgentEvent::Message { message }] if message.text == "Hello"
        ));
        assert_eq!(item(&mut parser, "completed", "child", message), []);
    }

    #[test]
    fn a_message_can_ask_questions_without_waiting() {
        let mut parser = parser();
        // Seen with the real CLI.
        let message = json!({
            "type": "agentMessage", "id": "call_1", "text": "Color?\n- Red\n- Blue",
            "delivery": "async", "questions": [{ "title": "Color?", "options": ["Red", "Blue"] }],
        });
        let events = item(&mut parser, "completed", "main", message.clone());
        let [
            AgentEvent::Message { .. },
            AgentEvent::QuestionsAsked { request },
        ] = events.as_slice()
        else {
            panic!("expected a message and its questions, got {events:?}");
        };
        assert_eq!(request.id, QuestionId::new("call_1"));
        assert!(!request.blocking);
        assert_eq!(request.questions[0].text, "Color?");
        assert_eq!(request.questions[0].options[1].label, "Blue");
        assert_eq!(item(&mut parser, "completed", "child", message), []);
    }

    #[test]
    fn reports_tools_with_what_they_returned() {
        let mut parser = parser();
        let command = json!({
            "type": "commandExecution", "id": "c", "command": "/bin/zsh -lc 'ls x'",
            "commandActions": [], "status": "failed", "exitCode": 1,
            "aggregatedOutput": "no such file",
        });
        let id = ToolCallId::new("c");
        assert_eq!(
            item(&mut parser, "started", "main", command.clone()),
            [AgentEvent::ToolStarted {
                id: id.clone(),
                name: "Shell".into(),
                kind: ToolKind::Builtin,
                summary: "ls x".into(),
            }]
        );
        assert_eq!(
            item(&mut parser, "completed", "main", command),
            [
                AgentEvent::ToolDetail {
                    id: id.clone(),
                    text: "no such file".into()
                },
                AgentEvent::ToolFinished { id, success: false },
            ]
        );

        let mcp = json!({
            "type": "mcpToolCall", "id": "m", "server": "docs", "tool": "find",
            "status": "completed", "arguments": { "q": 1 }, "pluginId": "helper@market",
            "result": { "content": [{ "type": "text", "text": "done" }] }, "error": null,
        });
        assert!(matches!(
            item(&mut parser, "started", "main", mcp).as_slice(),
            [AgentEvent::ToolStarted { kind: ToolKind::Mcp { server, tool, plugin }, .. }]
                if server == "docs" && tool == "find" && plugin.as_deref() == Some("helper")
        ));

        let skill = json!({
            "type": "commandExecution", "id": "s", "command": "cat", "status": "inProgress",
            "commandActions": [
                { "type": "read", "command": "cat", "path": "/x/skills/hello/SKILL.md" },
            ],
        });
        assert!(matches!(
            item(&mut parser, "started", "main", skill).as_slice(),
            [AgentEvent::ToolStarted { kind: ToolKind::Skill { name, .. }, .. }] if name == "hello"
        ));
    }

    #[test]
    fn an_edit_is_asked_with_its_changes_and_can_be_withdrawn() {
        let mut parser = parser();
        let edit = json!({
            "type": "fileChange", "id": "e", "status": "inProgress",
            "changes": [
                { "path": "/repo/a.txt", "kind": { "type": "update" }, "diff": "-one\n+two\n" },
            ],
        });
        item(&mut parser, "started", "main", edit);

        let ask = |parser: &mut Parser| {
            let method = "item/fileChange/requestApproval";
            let params = json!({ "threadId": "main", "turnId": "t1", "itemId": "e" });
            let line = json!({ "params": params }).to_string();
            let mut outputs = parser.parse(method, Some(0.into()), line.as_bytes());
            let Some(Output::Event(AgentEvent::PermissionRequested { request })) = outputs.pop()
            else {
                panic!("not asked");
            };
            request
        };
        let request = ask(&mut parser);
        assert_eq!(
            (request.tool.as_str(), request.summary.as_str()),
            ("Edit", "repo/a.txt")
        );
        assert!(request.detail.contains("+two"));

        let resolved = json!({ "threadId": "main", "requestId": 0 });
        let method = "serverRequest/resolved";
        assert_eq!(
            notify(&mut parser, method, resolved.clone()),
            [AgentEvent::PermissionCancelled { id: request.id }]
        );

        // The CLI also says so after an answer, which cancels nothing.
        let request = ask(&mut parser);
        let answer = parser
            .pending()
            .answer(&request.id, PermissionDecision::Allow);
        assert!(answer.is_some());
        assert_eq!(notify(&mut parser, method, resolved), []);
    }

    #[test]
    fn counts_what_a_turn_used_with_its_subagents() {
        let mut parser = parser();
        begin(&mut parser, "main", "t1");
        assert_eq!(
            tokens(&mut parser, "main", "t1", [100, 40, 10], [100, 40, 10]),
            [AgentEvent::ContextSize { tokens: 110 }]
        );
        begin(&mut parser, "child", "c1");
        assert_eq!(
            tokens(&mut parser, "child", "c1", [50, 0, 5], [50, 0, 5]),
            []
        );
        end(&mut parser, "child", "c1");
        tokens(&mut parser, "main", "t1", [300, 200, 30], [200, 160, 20]);
        assert_eq!(
            end(&mut parser, "main", "t1"),
            [usage(150, 200, 35), AgentEvent::TurnCompleted]
        );

        begin(&mut parser, "main", "t2");
        tokens(&mut parser, "main", "t2", [310, 200, 31], [10, 0, 1]);
        assert_eq!(
            end(&mut parser, "main", "t2"),
            [usage(10, 0, 1), AgentEvent::TurnCompleted]
        );
    }

    #[test]
    fn a_resumed_conversation_is_not_counted_again() {
        let mut parser = parser();
        assert_eq!(
            tokens(&mut parser, "main", "old", [900, 800, 90], [100, 50, 10]),
            [AgentEvent::ContextSize { tokens: 110 }]
        );
        begin(&mut parser, "main", "t1");
        tokens(&mut parser, "main", "t1", [1000, 850, 95], [100, 50, 5]);
        assert_eq!(
            end(&mut parser, "main", "t1"),
            [usage(50, 50, 5), AgentEvent::TurnCompleted]
        );
    }

    #[test]
    fn a_subagent_works_and_finishes_without_ending_the_turn() {
        let mut parser = parser();
        let activity = |kind: &str| {
            json!({
                "type": "subAgentActivity", "id": "x", "kind": kind,
                "agentThreadId": "child", "agentPath": "/root/fix_tests",
            })
        };
        let id = SubagentId::new("child");
        let started = [AgentEvent::SubagentStarted {
            subagent: Subagent {
                id: id.clone(),
                name: "fix tests".into(),
                agent: None,
            },
        }];
        assert_eq!(
            item(&mut parser, "started", "main", activity("started")),
            started
        );
        assert_eq!(begin(&mut parser, "child", "c1"), []);
        assert_eq!(parser.turns().of("child").as_deref(), Some("c1"));

        assert_eq!(
            end(&mut parser, "child", "c1"),
            [AgentEvent::SubagentFinished { id }]
        );
        assert_eq!(parser.turns().of("child"), None);
        assert_eq!(
            item(&mut parser, "started", "main", activity("completed")),
            []
        );
        // It can get more work.
        assert_eq!(begin(&mut parser, "child", "c2"), started);
    }

    #[test]
    fn keeps_both_limits_when_an_update_brings_one() {
        let mut parser = parser();
        let window = |used: u32, minutes: u32| json!({ "usedPercent": used, "windowDurationMins": minutes, "resetsAt": 1000 });
        let limit = |used: f64, minutes| UsageLimit {
            window_minutes: minutes,
            used_percent: used,
            resets_at: Some(1_000_000),
        };
        let mut update = |limits: Value| {
            let params = json!({ "rateLimits": limits });
            notify(&mut parser, "account/rateLimits/updated", params)
        };

        update(json!({
            "limitId": "codex", "primary": window(1, 300), "secondary": window(2, 10_080),
        }));
        assert_eq!(
            update(json!({ "primary": window(5, 300), "secondary": null })),
            [AgentEvent::Limits {
                limits: vec![limit(5.0, 300), limit(2.0, 10_080)]
            }]
        );
        assert_eq!(
            update(json!({ "limitId": "other", "primary": window(99, 300) })),
            []
        );
    }

    #[test]
    fn a_failed_turn_says_why_and_a_stopped_one_just_ends() {
        let mut parser = parser();
        let mut finish = |turn_: Value| turn(&mut parser, "completed", "main", turn_);
        let failed = |info: Value| {
            let error = json!({ "message": "It broke", "codexErrorInfo": info });
            json!({ "id": "t", "status": "failed", "error": error })
        };

        assert_eq!(
            finish(failed(json!({ "httpConnectionFailed": {} }))),
            [AgentEvent::Failed {
                message: "It broke".into()
            }]
        );
        assert!(matches!(
            finish(failed("unauthorized".into())).as_slice(),
            [AgentEvent::Failed { message }] if message.contains("codex login")
        ));
        assert_eq!(
            finish(json!({ "id": "t", "status": "interrupted" })),
            [AgentEvent::TurnCompleted]
        );
    }

    #[test]
    fn tells_only_of_the_errors_of_the_session_that_are_tried_again() {
        let mut parser = parser();
        let mut error = |thread: &str, retries: bool| {
            let params = json!({
                "threadId": thread, "turnId": "t", "willRetry": retries,
                "error": { "message": "Reconnecting... 1/5" },
            });
            notify(&mut parser, "error", params)
        };

        let reason = Some("Reconnecting... 1/5".into());
        assert_eq!(error("main", true), [AgentEvent::Retrying { reason }]);
        assert_eq!(error("main", false), []);
        assert_eq!(error("child", true), []);
    }

    #[test]
    fn ignores_what_it_does_not_know() {
        let mut parser = parser();
        assert_eq!(notify(&mut parser, "new/thing", json!({ "a": 1 })), []);
        let new_item = json!({ "type": "newItem", "id": "n" });
        assert_eq!(item(&mut parser, "started", "main", new_item), []);
        assert!(
            parser
                .parse("item/started", None, b"{\"params\":3}")
                .is_empty()
        );
    }
}
