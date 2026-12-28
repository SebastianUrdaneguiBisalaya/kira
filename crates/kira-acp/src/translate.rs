//! Translates what the CLI says into provider-agnostic events.

use std::{collections::HashMap, sync::Arc};

use kira_core::{
    AgentEvent, Message, PermissionMode, PermissionRequest, QuestionRequest, ResumeToken, Role,
    SlashCommand, Subagent, SubagentId, ToolCallId, ToolKind, Usage,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::{
    Child, Described, Dialect, Folder, Meaning, ToolCall,
    approval::{Offer, Pending, answer},
    one_line, question,
    tool::Block,
    turns::Turns,
};

/// What a line leads to.
#[derive(Debug, PartialEq)]
pub(crate) enum Output {
    Event(AgentEvent),
    /// A message for the CLI.
    Reply(Value),
}

impl From<AgentEvent> for Output {
    fn from(event: AgentEvent) -> Self {
        Self::Event(event)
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
struct Notification {
    update: Update,
}

/// Unknown kinds are ignored, so a newer CLI does not break sessions.
#[derive(Deserialize)]
#[serde(
    tag = "sessionUpdate",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum Update {
    AgentMessageChunk {
        content: Block,
        message_id: Option<String>,
    },
    AgentThoughtChunk {
        content: Block,
        message_id: Option<String>,
    },
    ToolCall(ToolCall),
    #[serde(rename = "tool_call_update")]
    ToolProgress(ToolCall),
    #[serde(rename = "usage_update")]
    Usage {
        #[serde(default)]
        used: u64,
        size: Option<u64>,
        cost: Option<Cost>,
    },
    #[serde(rename = "available_commands_update")]
    Commands {
        #[serde(default)]
        available_commands: Vec<Command>,
    },
    #[serde(rename = "current_mode_update")]
    Mode {
        current_mode_id: String,
    },
    #[serde(rename = "session_info_update")]
    Info {
        #[serde(rename = "_meta", default)]
        meta: Value,
    },
    #[serde(other)]
    Other,
}

/// What the conversation has cost since it started.
#[derive(Deserialize)]
struct Cost {
    amount: f64,
    currency: String,
}

#[derive(Deserialize)]
struct Command {
    name: String,
    #[serde(default)]
    description: String,
    input: Option<CommandInput>,
}

#[derive(Deserialize)]
struct CommandInput {
    #[serde(default)]
    hint: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asked {
    tool_call: ToolCall,
    #[serde(default)]
    options: Vec<Offer>,
}

/// How a message ended.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ended {
    stop_reason: String,
    #[serde(default)]
    usage: Option<Tokens>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Tokens {
    /// Without the cached ones.
    input_tokens: u64,
    output_tokens: u64,
    cached_read_tokens: u64,
    cached_write_tokens: u64,
    thought_tokens: u64,
    total_tokens: u64,
}

impl Tokens {
    /// Everything the model wrote. Some CLIs count its reasoning apart, which only the total
    /// tells.
    fn written(&self) -> u64 {
        let parts = [
            self.input_tokens,
            self.output_tokens,
            self.cached_read_tokens,
            self.cached_write_tokens,
            self.thought_tokens,
        ];
        let all = parts.into_iter().fold(0, u64::saturating_add);
        let apart = if all == self.total_tokens {
            self.thought_tokens
        } else {
            0
        };
        self.output_tokens.saturating_add(apart)
    }
}

/// What is being written.
struct Writing {
    reasoning: bool,
    /// The CLI's id of the message, if it says it.
    id: Option<String>,
    text: String,
}

impl Writing {
    /// The finished text, unless it is blank.
    fn event(mut self) -> Option<AgentEvent> {
        self.text.truncate(self.text.trim_end().len());
        if self.text.is_empty() {
            return None;
        }
        Some(if self.reasoning {
            AgentEvent::Reasoning { text: self.text }
        } else {
            said(self.text)
        })
    }
}

fn said(text: String) -> AgentEvent {
    let role = Role::Assistant;
    AgentEvent::Message {
        message: Message { role, text },
    }
}

/// A subagent at work.
struct Running {
    id: SubagentId,
    /// The CLI's own id, once a call of it is seen.
    own: Option<String>,
    /// The CLI says when it ends. Otherwise it ends with the turn.
    reported: bool,
}

/// State needed across the lines of one session.
pub(crate) struct Translator {
    dialect: Arc<dyn Dialect>,
    mode: PermissionMode,
    folder: Folder,
    session: String,
    started: bool,
    turns: Turns,
    pending: Pending,
    commands: watch::Sender<Option<Vec<SlashCommand>>>,
    writing: Option<Writing>,
    /// Calls in progress that are shown.
    calls: HashMap<String, ToolCall>,
    /// Calls that do not say yet what they do.
    undescribed: HashMap<String, ToolCall>,
    subagents: Vec<Running>,
    context_window: Option<u64>,
    /// What the conversation had cost when it was last counted, in US dollars.
    spent_usd: f64,
    /// What it costs by now, if the CLI says it.
    cost_usd: Option<f64>,
    /// The agent works although no message is unanswered.
    by_itself: bool,
}

impl Translator {
    pub(crate) fn new(dialect: Arc<dyn Dialect>, mode: PermissionMode, folder: Folder) -> Self {
        Self {
            dialect,
            mode,
            folder,
            session: String::new(),
            started: false,
            turns: Turns::default(),
            pending: Pending::default(),
            commands: watch::Sender::new(None),
            writing: None,
            calls: HashMap::new(),
            undescribed: HashMap::new(),
            subagents: Vec::new(),
            context_window: None,
            spent_usd: 0.0,
            cost_usd: None,
            by_itself: false,
        }
    }

    pub(crate) fn dialect(&self) -> &Arc<dyn Dialect> {
        &self.dialect
    }

    pub(crate) fn turns(&self) -> Turns {
        self.turns.clone()
    }

    /// Whether nothing waits for the user.
    pub(crate) fn nothing_asked(&self) -> bool {
        self.pending.is_empty()
    }

    pub(crate) fn pending(&self) -> Pending {
        self.pending.clone()
    }

    /// The commands the CLI offers, once it says them.
    pub(crate) fn commands(&self) -> watch::Receiver<Option<Vec<SlashCommand>>> {
        self.commands.subscribe()
    }

    /// The conversation, once the CLI opens it.
    pub(crate) fn set_session(&mut self, session: &str) {
        session.clone_into(&mut self.session);
    }

    /// What the conversation has cost so far, which the CLI goes on counting from.
    pub(crate) fn set_spent(&mut self, usd: f64) {
        self.spent_usd = usd;
    }

    /// Whether the agent works by itself, without a message whose answer would tell the end.
    pub(crate) fn works_by_itself(&self) -> bool {
        self.by_itself
            && self.calls.is_empty()
            && self.pending.is_empty()
            && !self.has_reported_subagents()
    }

    fn has_reported_subagents(&self) -> bool {
        self.subagents.iter().any(|subagent| subagent.reported)
    }

    /// Returns what a notification or, if it has an `id`, a request leads to; often nothing.
    pub(crate) fn parse(&mut self, method: &str, id: Option<Value>, line: &[u8]) -> Vec<Output> {
        let mut out = Vec::new();
        match (method, id) {
            ("session/update", None) => {
                if let Some(Notification { update }) = params(line) {
                    self.update(update, &mut out);
                }
            }
            ("session/request_permission", Some(id)) => {
                self.works(&mut out);
                match params(line) {
                    Some(asked) => self.permission(id, asked, &mut out),
                    None => out.push(unsupported(&id)),
                }
            }
            ("elicitation/create", Some(id)) => {
                self.works(&mut out);
                self.question(id, params(line).unwrap_or_default(), &mut out);
            }
            (_, Some(id)) => out.push(unsupported(&id)),
            ("$/cancel_request", None) => {
                let params: Value = params(line).unwrap_or_default();
                let cancelled = params
                    .get("requestId")
                    .and_then(|id| self.pending.cancelled(id));
                out.extend(cancelled.map(Output::Event));
            }
            (method, None) => {
                let child = params(line).and_then(|params| self.dialect.child(method, &params));
                if let Some(child) = child {
                    self.child(child, &mut out);
                }
            }
        }
        out
    }

    /// The agent does something: it has read the oldest message that is unanswered.
    fn works(&mut self, out: &mut Vec<Output>) {
        if let Some(prompt) = self.turns.read_oldest() {
            self.read(prompt, out);
        }
        self.read_joined(out);
        if self.turns.is_idle() {
            self.by_itself = true;
        }
    }

    fn read(&mut self, prompt: Option<i64>, out: &mut Vec<Output>) {
        // The CLI saves the conversation with its first message: only then can it be resumed.
        if !self.started {
            self.started = true;
            let resume_token = Some(ResumeToken::new(&self.session));
            out.push(AgentEvent::Started { resume_token }.into());
        }
        out.extend(prompt.map(|id| AgentEvent::PromptsRead { ids: vec![id] }.into()));
    }

    /// Messages that joined the turn are read once the agent goes on.
    fn read_joined(&mut self, out: &mut Vec<Output>) {
        let ids = self.turns.take_joined();
        if !ids.is_empty() {
            out.push(AgentEvent::PromptsRead { ids }.into());
        }
    }

    /// A subagent of a CLI that reports them starts, goes on or ends.
    fn child(&mut self, child: Child, out: &mut Vec<Output>) {
        let known = self
            .subagents
            .iter()
            .position(|subagent| subagent.own.as_deref() == Some(&child.id));
        match (known, child.working) {
            (None, true) => {
                let id = SubagentId::new(&child.id);
                self.subagents.push(Running {
                    id: id.clone(),
                    own: Some(child.id),
                    reported: true,
                });
                let subagent = Subagent {
                    id,
                    name: child.name,
                    agent: None,
                };
                out.push(AgentEvent::SubagentStarted { subagent }.into());
            }
            (Some(index), false) => {
                let Running { id, .. } = self.subagents.remove(index);
                out.push(AgentEvent::SubagentFinished { id }.into());
            }
            _ => return,
        }
        // The agent goes on with what its subagents did, even after answering the user.
        if self.turns.is_idle() {
            self.by_itself = true;
        }
    }

    fn update(&mut self, update: Update, out: &mut Vec<Output>) {
        match update {
            Update::AgentMessageChunk {
                content,
                message_id,
            } => self.write(false, message_id, content, out),
            Update::AgentThoughtChunk {
                content,
                message_id,
            } => self.write(true, message_id, content, out),
            Update::ToolCall(call) => {
                self.works(out);
                self.flush(out);
                if self.dialect.is_described(&call) {
                    self.call(call, out);
                } else {
                    self.undescribed.insert(call.tool_call_id.clone(), call);
                }
            }
            Update::ToolProgress(newer) => {
                if let Some(mut call) = self.undescribed.remove(&newer.tool_call_id) {
                    call.update(newer);
                    self.update(Update::ToolCall(call), out);
                    return;
                }
                // Not one that ended or is not shown.
                let Some(mut call) = self.calls.remove(&newer.tool_call_id) else {
                    return;
                };
                self.works(out);
                call.update(newer);
                self.progress(call, out);
            }
            Update::Usage { used, size, cost } => {
                let cost = cost.filter(|cost| cost.currency == "USD");
                self.cost_usd = cost.map(|cost| cost.amount).or(self.cost_usd);
                self.context_window = size.or(self.context_window);
                if used > 0 {
                    out.push(AgentEvent::ContextSize { tokens: used }.into());
                }
            }
            Update::Commands { available_commands } => {
                let commands = available_commands.into_iter().map(|command| SlashCommand {
                    name: command.name,
                    description: command.description,
                    argument_hint: command.input.map(|input| input.hint).unwrap_or_default(),
                });
                self.commands.send_replace(Some(commands.collect()));
            }
            Update::Mode { current_mode_id } => {
                // Whoever changed it, the session keeps the mode the user chose in Kira. Planning
                // is never more freedom, so the user may ask the CLI for it.
                let chosen = self.dialect.mode(self.mode);
                let plan = self.dialect.mode(PermissionMode::Plan);
                if self.started && current_mode_id != chosen && current_mode_id != plan {
                    out.push(Output::Reply(json!({
                        "jsonrpc": "2.0",
                        // Nobody waits for the answer.
                        "id": "mode",
                        "method": "session/set_mode",
                        "params": { "sessionId": self.session, "modeId": chosen },
                    })));
                }
            }
            Update::Info { meta } => out.extend(self.dialect.retry(&meta).map(Output::Event)),
            Update::Other => {}
        }
    }

    fn write(
        &mut self,
        reasoning: bool,
        id: Option<String>,
        content: Block,
        out: &mut Vec<Output>,
    ) {
        let Some(text) = content.text.filter(|text| !text.is_empty()) else {
            return;
        };
        self.works(out);
        let goes_on = self
            .writing
            .as_ref()
            .is_some_and(|writing| writing.reasoning == reasoning && writing.id == id);
        if !goes_on {
            self.flush(out);
        }
        let writing = self.writing.get_or_insert_with(|| Writing {
            reasoning,
            id,
            text: String::new(),
        });
        // The CLI separates its messages with blank lines, which Kira does by itself.
        let text = if writing.text.is_empty() {
            text.trim_start().to_owned()
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        writing.text.push_str(&text);
        out.push(Output::Event(if reasoning {
            AgentEvent::ReasoningDelta { text }
        } else {
            AgentEvent::TextDelta { text }
        }));
    }

    /// Ends the text being written.
    fn flush(&mut self, out: &mut Vec<Output>) {
        let finished = self.writing.take().and_then(Writing::event);
        out.extend(finished.map(Output::Event));
    }

    fn call(&mut self, call: ToolCall, out: &mut Vec<Output>) {
        if self.dialect.subagent_of(&call.tool_call_id).is_some() {
            return;
        }
        match self.dialect.meaning(&call, &self.folder) {
            Meaning::Tool(Described {
                name,
                kind,
                summary,
            }) => {
                let id = ToolCallId::new(&call.tool_call_id);
                let started = AgentEvent::ToolStarted {
                    id,
                    name,
                    kind,
                    summary,
                };
                out.push(started.into());
                self.progress(call, out);
            }
            Meaning::Subagent(name) => {
                let id = SubagentId::new(&call.tool_call_id);
                self.subagents.push(Running {
                    id: id.clone(),
                    own: None,
                    reported: false,
                });
                let subagent = Subagent {
                    id,
                    name,
                    agent: None,
                };
                out.push(AgentEvent::SubagentStarted { subagent }.into());
            }
            Meaning::Hidden => {}
        }
    }

    /// Reports the end of a call, or keeps it until then.
    fn progress(&mut self, call: ToolCall, out: &mut Vec<Output>) {
        let Some(success) = call.success() else {
            self.calls.insert(call.tool_call_id.clone(), call);
            return;
        };
        let id = ToolCallId::new(&call.tool_call_id);
        if let Some(text) = call.output() {
            let id = id.clone();
            out.push(AgentEvent::ToolDetail { id, text }.into());
        }
        out.push(AgentEvent::ToolFinished { id, success }.into());
        if success {
            out.extend(self.dialect.said(&call).map(|text| said(text).into()));
        }
    }

    fn permission(&mut self, rpc_id: Value, asked: Asked, out: &mut Vec<Output>) {
        let Asked { tool_call, options } = asked;
        let described = match self.dialect.meaning(&tool_call, &self.folder) {
            Meaning::Tool(described) => described,
            Meaning::Subagent(summary) => Described {
                name: "Subagent".to_owned(),
                kind: ToolKind::Builtin,
                summary,
            },
            Meaning::Hidden => Described {
                name: tool_call.name.clone().unwrap_or_default(),
                kind: ToolKind::Builtin,
                summary: one_line(tool_call.title.as_deref().unwrap_or_default()),
            },
        };
        let id = self
            .pending
            .permission(&tool_call.tool_call_id, rpc_id, options);
        // Only what cannot change the project is worth asking the user for while planning.
        let may_plan = matches!(described.kind, ToolKind::Mcp { .. })
            || matches!(
                tool_call.kind.as_deref(),
                Some("read" | "search" | "fetch" | "think")
            );
        let refuses = !self.dialect.plans_without_changes();
        if self.mode == PermissionMode::Plan && refuses && !may_plan {
            let refused = self
                .pending
                .decide(&id, kira_core::PermissionDecision::Deny);
            out.extend(refused.map(Output::Reply));
            return;
        }
        let request = PermissionRequest {
            id,
            subagent: self.asking(&tool_call.tool_call_id),
            tool: described.name,
            summary: described.summary,
            detail: tool_call.whole(),
            shows_diff: tool_call.has_diff(),
        };
        out.push(AgentEvent::PermissionRequested { request }.into());
    }

    fn question(&mut self, rpc_id: Value, params: Value, out: &mut Vec<Output>) {
        let Some((form, questions)) = question::read(&params) else {
            out.push(Output::Reply(answer(&rpc_id, question::declined())));
            return;
        };
        let call = params
            .get("toolCallId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        self.flush(out);
        let request = QuestionRequest {
            id: self.pending.questions(call, rpc_id, form),
            subagent: self.asking(call),
            blocking: true,
            questions,
        };
        out.push(AgentEvent::QuestionsAsked { request }.into());
    }

    /// The subagent that makes a call. The CLI does not say which of the ones it started it is,
    /// so with several that is only known by its own id.
    fn asking(&mut self, call: &str) -> Option<SubagentId> {
        let own = self.dialect.subagent_of(call)?;
        let known = self
            .subagents
            .iter()
            .find(|subagent| subagent.own.as_deref() == Some(own));
        if let Some(subagent) = known {
            return Some(subagent.id.clone());
        }
        let mut unknown = self
            .subagents
            .iter_mut()
            .filter(|subagent| subagent.own.is_none());
        match (unknown.next(), unknown.next()) {
            (Some(only), None) => {
                only.own = Some(own.to_owned());
                Some(only.id.clone())
            }
            _ => Some(SubagentId::new(own)),
        }
    }

    /// The CLI finished answering the message of `request`, or failed.
    pub(crate) fn answered(
        &mut self,
        request: u64,
        result: std::result::Result<Value, String>,
    ) -> Vec<Output> {
        let mut out = Vec::new();
        if let Some(prompt) = self.turns.read(request) {
            self.read(prompt, &mut out);
        }
        self.read_joined(&mut out);
        self.turns.remove(request);
        let ended = result.and_then(|result| {
            serde_json::from_value::<Ended>(result).map_err(|error| error.to_string())
        });
        let mut failure = None;
        match ended {
            Ok(Ended { stop_reason, usage }) => {
                if let Some(tokens) = usage {
                    let usage = Usage {
                        input_tokens: tokens
                            .input_tokens
                            .saturating_add(tokens.cached_write_tokens),
                        output_tokens: tokens.written(),
                        cached_input_tokens: tokens.cached_read_tokens,
                        cost_usd: self.cost_usd.map(|cost| {
                            let added = (cost - self.spent_usd).max(0.0);
                            self.spent_usd = cost;
                            added
                        }),
                    };
                    let context_window = self.context_window;
                    out.push(
                        AgentEvent::Usage {
                            usage,
                            context_window,
                        }
                        .into(),
                    );
                }
                if !matches!(stop_reason.as_str(), "end_turn" | "cancelled") {
                    failure = Some(format!("The agent stopped: {stop_reason}"));
                }
            }
            Err(message) => failure = Some(message),
        }
        let goes_on = !self.turns.is_idle();
        let waits = self.has_reported_subagents();
        if (goes_on || waits) && failure.is_none() {
            if !goes_on {
                self.by_itself = true;
                self.flush(&mut out);
            }
            return out;
        }
        self.end(&mut out);
        if goes_on {
            out.push(AgentEvent::TurnFollows.into());
        }
        out.push(Output::Event(match failure {
            Some(message) => AgentEvent::Failed { message },
            None => AgentEvent::TurnCompleted,
        }));
        out
    }

    /// The agent worked by itself and has gone quiet.
    pub(crate) fn quiet(&mut self) -> Vec<Output> {
        let mut out = Vec::new();
        self.end(&mut out);
        out.push(AgentEvent::TurnCompleted.into());
        out
    }

    /// Closes everything a turn leaves open. A CLI that does not say when a subagent ends
    /// does not end the turn while one works.
    fn end(&mut self, out: &mut Vec<Output>) {
        self.by_itself = false;
        self.flush(out);
        for (event, reply) in self.pending.withdraw() {
            out.push(event.into());
            out.push(Output::Reply(reply));
        }
        self.undescribed.clear();
        for (id, _) in self.calls.drain() {
            let id = ToolCallId::new(id);
            let success = false;
            out.push(AgentEvent::ToolFinished { id, success }.into());
        }
        for Running { id, .. } in self.subagents.drain(..) {
            out.push(AgentEvent::SubagentFinished { id }.into());
        }
    }
}

fn unsupported(id: &Value) -> Output {
    Output::Reply(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32601, "message": "Kira does not support this request" },
    }))
}

#[cfg(test)]
mod tests {
    use kira_core::ProviderId;

    use super::*;

    struct Plain;

    impl Dialect for Plain {
        fn provider(&self) -> ProviderId {
            ProviderId::new("plain")
        }

        fn mode(&self, _mode: PermissionMode) -> &'static str {
            "ask"
        }

        fn meaning(&self, _call: &ToolCall, _folder: &Folder) -> Meaning {
            Meaning::Hidden
        }
    }

    fn translator() -> Translator {
        let folder = Folder::new(std::env::temp_dir()).expect("folder");
        Translator::new(Arc::new(Plain), PermissionMode::Ask, folder)
    }

    fn events(outputs: Vec<Output>) -> Vec<AgentEvent> {
        let events = outputs.into_iter().filter_map(|output| match output {
            Output::Event(event) => Some(event),
            Output::Reply(_) => None,
        });
        events.collect()
    }

    fn update(translator: &mut Translator, update: Value) -> Vec<AgentEvent> {
        let line = json!({ "params": { "update": update } }).to_string();
        events(translator.parse("session/update", None, line.as_bytes()))
    }

    fn chunk(text: &str) -> Value {
        json!({
            "sessionUpdate": "agent_message_chunk",
            "messageId": "m",
            "content": { "type": "text", "text": text },
        })
    }

    #[test]
    fn work_without_a_message_ends_when_it_goes_quiet() {
        let mut translator = translator();
        translator.turns().sent(1, None);
        update(&mut translator, chunk("a"));
        assert!(!translator.works_by_itself());
        translator.answered(1, Ok(json!({ "stopReason": "end_turn" })));
        assert!(!translator.works_by_itself());

        update(&mut translator, chunk("later"));
        assert!(translator.works_by_itself());
        assert_eq!(
            events(translator.quiet()),
            [said("later".to_owned()), AgentEvent::TurnCompleted]
        );
        assert!(!translator.works_by_itself());
    }

    #[test]
    fn text_is_one_message_without_blank_ends() {
        let mut translator = translator();
        translator.turns().sent(1, None);
        assert!(
            update(&mut translator, chunk("\n\n"))
                .iter()
                .all(|event| { !matches!(event, AgentEvent::TextDelta { .. }) })
        );
        update(&mut translator, chunk("a "));
        update(&mut translator, chunk("b\n"));
        let ended = events(translator.answered(1, Ok(json!({ "stopReason": "end_turn" }))));
        assert_eq!(ended, [said("a b".to_owned()), AgentEvent::TurnCompleted]);
    }

    #[test]
    fn a_turn_cut_short_says_why() {
        let mut translator = translator();
        translator.turns().sent(1, None);
        let ended = events(translator.answered(1, Ok(json!({ "stopReason": "max_tokens" }))));
        assert!(matches!(
            ended.last(),
            Some(AgentEvent::Failed { message }) if message.contains("max_tokens")
        ));
    }
}
