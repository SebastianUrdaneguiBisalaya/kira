//! Translates the CLI's JSON lines into provider-agnostic events.
//!
//! Unknown lines and fields are ignored, so that a newer CLI does not break
//! sessions. Only the fields in use are deserialized.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use kira_core::{
    AgentEvent, Message, PermissionId, PermissionRequest, Question, QuestionId, QuestionOption,
    QuestionRequest, ResumeToken, Role, Subagent, SubagentId, ToolCallId, Usage, UsageLimit,
};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::oneshot;

const SUMMARY_CHARS: usize = 200;
/// The most of a tool's output that is kept, to show when the user opens the call.
const OUTPUT_CHARS: usize = 8_000;

/// Input of each tool waiting for approval, by request id. Approving means
/// sending it back, so it is shared with whoever answers.
pub(crate) type PendingInputs = Arc<Mutex<HashMap<String, Pending>>>;

/// A request waiting for the user, with the tool's input as the CLI sent it.
#[derive(Debug)]
pub(crate) enum Pending {
    Permission(Value),
    Questions(Value),
}

/// Id of the request that adds Kira's tools.
pub(crate) const TOOLS_REQUEST: &str = "kira-tools";

/// The tool the agent asks the user with.
const ASK_TOOL: &str = "AskUserQuestion";

/// Input of [`ASK_TOOL`].
#[derive(Deserialize)]
struct AskInput {
    questions: Vec<AskedQuestion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AskedQuestion {
    question: String,
    header: Option<String>,
    #[serde(default)]
    options: Vec<AskedOption>,
    #[serde(default)]
    multi_select: bool,
}

#[derive(Deserialize)]
struct AskedOption {
    label: String,
    description: Option<String>,
}

impl From<AskedQuestion> for Question {
    fn from(asked: AskedQuestion) -> Self {
        let options = asked.options.into_iter().map(|option| QuestionOption {
            label: option.label,
            description: option.description,
        });
        Self {
            header: asked.header,
            text: asked.question,
            options: options.collect(),
            multiple: asked.multi_select,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Line {
    System(System),
    StreamEvent {
        event: StreamEvent,
        parent_tool_use_id: Option<String>,
        /// Only on the first piece of a reply: the messages it answers.
        user_message_uuids: Option<Vec<String>>,
    },
    Assistant {
        message: Body,
        parent_tool_use_id: Option<String>,
        user_message_uuids: Option<Vec<String>>,
    },
    User {
        message: Body,
        parent_tool_use_id: Option<String>,
        uuid: Option<String>,
        /// A message Kira wrote, sent back when the agent reads it.
        #[serde(rename = "isReplay", default)]
        is_replay: bool,
    },
    Result(Outcome),
    ControlRequest {
        request_id: String,
        request: Control,
    },
    ControlCancelRequest {
        request_id: String,
    },
    ControlResponse {
        response: ControlAnswer,
    },
    RateLimitEvent {
        rate_limit_info: RateLimitInfo,
    },
    #[serde(other)]
    Other,
}

/// The CLI's answer to a request of Kira.
#[derive(Deserialize)]
struct ControlAnswer {
    request_id: String,
}

/// Only a subscription reports windows; without them there is nothing to show.
#[derive(Deserialize)]
struct RateLimitInfo {
    #[serde(default, rename = "unifiedWindows")]
    windows: Option<Windows>,
}

#[derive(Deserialize)]
struct Windows {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    /// Share of the window used, from 0 to 1.
    utilization: f64,
    /// Seconds since the Unix epoch.
    #[serde(rename = "resetsAt")]
    resets_at: Option<i64>,
}

fn limits(info: RateLimitInfo) -> Option<AgentEvent> {
    let windows = info.windows?;
    let limits: Vec<UsageLimit> = [
        (5 * 60, windows.five_hour),
        (7 * 24 * 60, windows.seven_day),
    ]
    .into_iter()
    .filter_map(|(window_minutes, window)| {
        window.map(|window| UsageLimit {
            window_minutes,
            used_percent: window.utilization * 100.0,
            resets_at: window.resets_at.map(|seconds| seconds.saturating_mul(1000)),
        })
    })
    .collect();
    (!limits.is_empty()).then_some(AgentEvent::Limits { limits })
}

#[derive(Deserialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
enum Control {
    CanUseTool {
        tool_name: String,
        input: Value,
        /// Set when a subagent, not the main agent, asks.
        #[serde(default)]
        agent_id: Option<String>,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct System {
    subtype: String,
    session_id: Option<String>,
    task_id: Option<String>,
    task_type: Option<String>,
    subagent_type: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct StreamEvent {
    delta: Option<Delta>,
}

#[derive(Deserialize)]
struct Delta {
    #[serde(rename = "type")]
    kind: Option<String>,
    text: Option<String>,
    thinking: Option<String>,
}

#[derive(Deserialize)]
struct Body {
    content: Content,
    /// Present on the agent's messages: what that one request read and wrote.
    #[serde(default)]
    usage: Option<Tokens>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Blocks(Vec<Block>),
    /// Plain text echoes of user input, which Kira already has.
    Text(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    Thinking {
        thinking: String,
    },
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    ToolResult {
        tool_use_id: String,
        is_error: Option<bool>,
        #[serde(default)]
        content: Option<ResultContent>,
    },
    #[serde(other)]
    Other,
}

/// What a tool returned: a string, or blocks of which only the text is kept.
#[derive(Deserialize)]
#[serde(untagged)]
enum ResultContent {
    Text(String),
    Blocks(Vec<ResultBlock>),
}

#[derive(Deserialize)]
struct ResultBlock {
    text: Option<String>,
}

impl ResultContent {
    /// The text, cut to [`OUTPUT_CHARS`] so a huge output never sits in memory or in the UI.
    fn into_text(self) -> String {
        let mut text = match self {
            Self::Text(text) => text,
            Self::Blocks(blocks) => blocks
                .into_iter()
                .filter_map(|block| block.text)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        if let Some((end, _)) = text.char_indices().nth(OUTPUT_CHARS) {
            text.truncate(end);
            text.push('…');
        }
        text
    }
}

#[derive(Deserialize)]
struct Outcome {
    subtype: String,
    #[serde(default)]
    is_error: bool,
    result: Option<String>,
    errors: Option<Vec<String>>,
    api_error_status: Option<u16>,
    total_cost_usd: Option<f64>,
    usage: Option<Tokens>,
    /// Every message the turn answered.
    user_message_uuids: Option<Vec<String>>,
    /// Messages of the user still waiting; each gets read in a turn that starts by itself.
    queued_turn_count: Option<u64>,
    /// Per model; the keys are model names.
    #[serde(rename = "modelUsage", default)]
    model_usage: HashMap<String, ModelUsage>,
}

#[derive(Deserialize)]
struct ModelUsage {
    #[serde(rename = "contextWindow")]
    context_window: Option<u64>,
}

#[derive(Deserialize)]
struct Tokens {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}

/// What every prompt's UUID starts with: a valid version 4 one, with the id in its last group.
const PROMPT_UUID: &str = "00000000-0000-4000-8000-";

/// The UUID the CLI knows a prompt by, which it echoes when the agent reads it. Made from the id,
/// so telling them apart needs no table that grows with the session.
pub(crate) fn prompt_uuid(id: i64) -> String {
    format!("{PROMPT_UUID}{id:012x}")
}

/// The prompts the CLI says were read, if any is Kira's.
fn prompts_read(uuids: Option<Vec<String>>) -> Option<AgentEvent> {
    let ids: Vec<i64> = uuids?
        .iter()
        .filter_map(|uuid| i64::from_str_radix(uuid.strip_prefix(PROMPT_UUID)?, 16).ok())
        .collect();
    (!ids.is_empty()).then_some(AgentEvent::PromptsRead { ids })
}

/// State needed across the lines of one session.
pub(crate) struct Parser {
    started: bool,
    /// Cost total already reported. The CLI reports a running total that, on a
    /// resumed conversation, includes earlier runs, so it starts from what Kira
    /// recorded: the first turn then adds whatever the history is missing.
    cost_so_far: f64,
    subagents: HashSet<String>,
    pending: PendingInputs,
    /// The skill the agent loaded last. Its instructions arrive afterwards as
    /// text of the user's role, and belong to that call.
    skill_call: Option<ToolCallId>,
    /// Told when the CLI answers about Kira's tools.
    tools_added: Option<oneshot::Sender<()>>,
}

impl Parser {
    pub(crate) fn new(spent_usd: f64) -> Self {
        Self {
            started: false,
            cost_so_far: spent_usd,
            subagents: HashSet::new(),
            pending: PendingInputs::default(),
            skill_call: None,
            tools_added: None,
        }
    }

    /// Completes when the CLI answers [`TOOLS_REQUEST`].
    pub(crate) fn expect_tools(&mut self) -> oneshot::Receiver<()> {
        let (sender, answered) = oneshot::channel();
        self.tools_added = Some(sender);
        answered
    }

    pub(crate) fn pending_inputs(&self) -> PendingInputs {
        Arc::clone(&self.pending)
    }

    /// Returns the events a line stands for, often none.
    pub(crate) fn parse(&mut self, line: &[u8]) -> Vec<AgentEvent> {
        let Ok(line) = serde_json::from_slice::<Line>(line) else {
            return Vec::new();
        };
        match line {
            Line::System(system) => self.system(system).into_iter().collect(),
            // Lines with a parent belong to a subagent's own conversation.
            Line::StreamEvent {
                event,
                parent_tool_use_id: None,
                user_message_uuids,
            } => prompts_read(user_message_uuids)
                .into_iter()
                .chain(text_delta(event))
                .collect(),
            Line::Assistant {
                message,
                parent_tool_use_id: None,
                user_message_uuids,
            } => {
                let context = message.usage.as_ref().map(|tokens| {
                    tokens
                        .input_tokens
                        .saturating_add(tokens.cache_creation_input_tokens)
                        .saturating_add(tokens.cache_read_input_tokens)
                });
                let mut events = self.blocks(message, Role::Assistant);
                if let Some(tokens) = context.filter(|tokens| *tokens > 0) {
                    events.insert(0, AgentEvent::ContextSize { tokens });
                }
                // Before the reply, which answers them.
                if let Some(read) = prompts_read(user_message_uuids) {
                    events.insert(0, read);
                }
                events
            }
            // The only sign of a message read in the middle of a turn. Its text is the
            // user's own, so nothing else is taken from it.
            Line::User {
                is_replay: true,
                parent_tool_use_id: None,
                uuid,
                ..
            } => prompts_read(uuid.map(|uuid| vec![uuid]))
                .into_iter()
                .collect(),
            Line::User {
                message,
                parent_tool_use_id: None,
                ..
            } => self.blocks(message, Role::User),
            Line::Result(outcome) => self.outcome(outcome),
            Line::RateLimitEvent { rate_limit_info } => {
                limits(rate_limit_info).into_iter().collect()
            }
            Line::ControlRequest {
                request_id,
                request:
                    Control::CanUseTool {
                        tool_name,
                        input,
                        agent_id,
                    },
            } => vec![self.permission(request_id, tool_name, input, agent_id)],
            Line::ControlResponse { response } if response.request_id == TOOLS_REQUEST => {
                if let Some(added) = self.tools_added.take() {
                    // Fails if nobody waits anymore.
                    let _ = added.send(());
                }
                Vec::new()
            }
            Line::ControlCancelRequest { request_id } => {
                let withdrawn = lock(&self.pending).remove(&request_id);
                withdrawn
                    .map(|pending| match pending {
                        Pending::Permission(_) => AgentEvent::PermissionCancelled {
                            id: PermissionId::new(request_id),
                        },
                        Pending::Questions(_) => AgentEvent::QuestionsCancelled {
                            id: QuestionId::new(request_id),
                        },
                    })
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn permission(
        &mut self,
        request_id: String,
        tool: String,
        input: Value,
        agent_id: Option<String>,
    ) -> AgentEvent {
        // Questions Kira cannot read are shown as any other tool.
        if tool == ASK_TOOL
            && let Ok(AskInput { questions }) = AskInput::deserialize(&input)
            && !questions.is_empty()
        {
            let request = QuestionRequest {
                id: QuestionId::new(request_id.clone()),
                subagent: agent_id.map(SubagentId::new),
                blocking: true,
                questions: questions.into_iter().map(Question::from).collect(),
            };
            lock(&self.pending).insert(request_id, Pending::Questions(input));
            return AgentEvent::QuestionsAsked { request };
        }
        let request = PermissionRequest {
            id: PermissionId::new(request_id.clone()),
            subagent: agent_id.map(SubagentId::new),
            tool,
            summary: summarize(&input),
            detail: format!("{input:#}"),
            shows_diff: false,
        };
        lock(&self.pending).insert(request_id, Pending::Permission(input));
        AgentEvent::PermissionRequested { request }
    }

    fn system(&mut self, system: System) -> Option<AgentEvent> {
        match system.subtype.as_str() {
            // Sent again on every turn; only the first one matters.
            "init" if !self.started => {
                self.started = true;
                Some(AgentEvent::Started {
                    resume_token: system.session_id.map(ResumeToken::new),
                })
            }
            "task_started" => {
                let is_agent = system.task_type.as_deref() == Some("local_agent")
                    || system.subagent_type.is_some();
                let id = system.task_id.filter(|_| is_agent)?;
                self.subagents.insert(id.clone());
                Some(AgentEvent::SubagentStarted {
                    subagent: Subagent {
                        id: SubagentId::new(id),
                        name: system.description.unwrap_or_default(),
                        agent: None,
                    },
                })
            }
            "task_notification" => {
                let id = system.task_id?;
                self.subagents
                    .remove(&id)
                    .then(|| AgentEvent::SubagentFinished {
                        id: SubagentId::new(id),
                    })
            }
            // It only gives a code for what went wrong.
            "api_retry" => Some(AgentEvent::Retrying { reason: None }),
            _ => None,
        }
    }

    fn outcome(&mut self, outcome: Outcome) -> Vec<AgentEvent> {
        let mut events = Vec::with_capacity(4);
        self.skill_call = None;
        events.extend(prompts_read(outcome.user_message_uuids));
        let cost_usd = outcome.total_cost_usd.map(|total| {
            // A total below what was recorded means the CLI started counting again: the total
            // is then this turn's own.
            if total >= self.cost_so_far {
                total - self.cost_so_far
            } else {
                total
            }
        });
        self.cost_so_far = outcome.total_cost_usd.unwrap_or(self.cost_so_far);
        if let Some(tokens) = outcome.usage {
            events.push(AgentEvent::Usage {
                usage: Usage {
                    input_tokens: tokens
                        .input_tokens
                        .saturating_add(tokens.cache_creation_input_tokens),
                    output_tokens: tokens.output_tokens,
                    cached_input_tokens: tokens.cache_read_input_tokens,
                    cost_usd,
                },
                // The turn may have used several models; the largest window is the
                // one the main conversation can fill.
                context_window: outcome
                    .model_usage
                    .values()
                    .filter_map(|model| model.context_window)
                    .max(),
            });
        }
        if outcome.queued_turn_count.is_some_and(|waiting| waiting > 0) {
            events.push(AgentEvent::TurnFollows);
        }
        events.push(if outcome.is_error || outcome.subtype != "success" {
            let message = if outcome.api_error_status == Some(401) {
                "Not signed in to Claude. Sign in with the `claude` command.".to_owned()
            } else {
                outcome
                    .result
                    .or_else(|| outcome.errors.map(|errors| errors.join("\n")))
                    .filter(|message| !message.is_empty())
                    .unwrap_or_else(|| format!("The agent stopped: {}", outcome.subtype))
            };
            AgentEvent::Failed { message }
        } else {
            AgentEvent::TurnCompleted
        });
        events
    }
}

/// The map stays consistent even if a holder panicked.
pub(crate) fn lock(pending: &PendingInputs) -> std::sync::MutexGuard<'_, HashMap<String, Pending>> {
    pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn text_delta(event: StreamEvent) -> Option<AgentEvent> {
    let delta = event.delta?;
    // Empty fragments carry nothing to show.
    match delta.kind.as_deref()? {
        "text_delta" => delta.text.map(|text| AgentEvent::TextDelta { text }),
        "thinking_delta" => delta
            .thinking
            .filter(|text| !text.is_empty())
            .map(|text| AgentEvent::ReasoningDelta { text }),
        _ => None,
    }
}

impl Parser {
    /// The events of a message. Text of the user's role is context the CLI
    /// adds for the agent, not conversation: a skill's instructions are kept
    /// as the detail of the call that loaded them and the rest is dropped.
    fn blocks(&mut self, body: Body, from: Role) -> Vec<AgentEvent> {
        let Content::Blocks(blocks) = body.content else {
            return Vec::new();
        };
        let mut events = Vec::with_capacity(blocks.len());
        for block in blocks {
            match block {
                Block::Text { text } if from == Role::Assistant => {
                    events.push(AgentEvent::Message {
                        message: Message {
                            role: Role::Assistant,
                            text,
                        },
                    });
                }
                Block::Text { text } => {
                    if let Some(id) = self.skill_call.take() {
                        events.push(AgentEvent::ToolDetail { id, text });
                    }
                }
                // Redacted reasoning arrives empty.
                Block::Thinking { thinking } if !thinking.is_empty() => {
                    events.push(AgentEvent::Reasoning { text: thinking });
                }
                Block::Thinking { .. } | Block::Other => {}
                Block::ToolUse { id, name, input } => {
                    let kind = crate::tools::classify(&name, &input);
                    let id = ToolCallId::new(id);
                    self.skill_call =
                        matches!(kind, kira_core::ToolKind::Skill { .. }).then(|| id.clone());
                    events.push(AgentEvent::ToolStarted {
                        id,
                        summary: summarize(&input),
                        kind,
                        name,
                    });
                }
                Block::ToolResult {
                    tool_use_id,
                    is_error,
                    content,
                } => {
                    let id = ToolCallId::new(tool_use_id);
                    let text = content.map(ResultContent::into_text).unwrap_or_default();
                    if !text.trim().is_empty() {
                        events.push(AgentEvent::ToolDetail {
                            id: id.clone(),
                            text,
                        });
                    }
                    events.push(AgentEvent::ToolFinished {
                        id,
                        success: !is_error.unwrap_or(false),
                    });
                }
            }
        }
        events
    }
}

/// First line of the most descriptive argument of a tool call.
fn summarize(input: &Value) -> String {
    [
        "description",
        "file_path",
        "command",
        "pattern",
        "url",
        "query",
    ]
    .iter()
    .find_map(|key| input.get(key)?.as_str())
    .and_then(|value| value.lines().next())
    .map(|line| line.chars().take(SUMMARY_CHARS).collect())
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from a real run of CLI 2.1.345, plus a subagent.
    const TURN: &str = include_str!("../tests/fixtures/turn.jsonl");
    const QUEUED: &str = include_str!("../tests/fixtures/queued.jsonl");

    fn parse_all(parser: &mut Parser, lines: &str) -> Vec<AgentEvent> {
        lines
            .lines()
            .flat_map(|line| parser.parse(line.as_bytes()))
            .collect()
    }

    #[test]
    fn reads_the_usage_limits_of_the_account() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"five_hour":{"utilization":0.25,"resetsAt":100},"seven_day":{"utilization":0.5}}}}"#;

        let events = Parser::new(0.0).parse(line.as_bytes());

        let limit = |window_minutes, used_percent, resets_at| UsageLimit {
            window_minutes,
            used_percent,
            resets_at,
        };
        assert_eq!(
            events,
            [AgentEvent::Limits {
                limits: vec![limit(300, 25.0, Some(100_000)), limit(10_080, 50.0, None)],
            }]
        );
    }

    #[test]
    fn translates_a_whole_turn() {
        let events = parse_all(&mut Parser::new(0.0), TURN);

        assert_eq!(
            events,
            vec![
                AgentEvent::Started {
                    resume_token: Some(ResumeToken::new("session-1")),
                },
                AgentEvent::ToolStarted {
                    id: ToolCallId::new("toolu_1"),
                    name: "Read".to_owned(),
                    kind: kira_core::ToolKind::Builtin,
                    summary: "/project/note.txt".to_owned(),
                },
                AgentEvent::ToolDetail {
                    id: ToolCallId::new("toolu_1"),
                    text: "kira".to_owned(),
                },
                AgentEvent::ToolFinished {
                    id: ToolCallId::new("toolu_1"),
                    success: true,
                },
                AgentEvent::SubagentStarted {
                    subagent: Subagent {
                        id: SubagentId::new("task-1"),
                        name: "Write tests".to_owned(),
                        agent: None,
                    },
                },
                AgentEvent::SubagentFinished {
                    id: SubagentId::new("task-1"),
                },
                AgentEvent::ReasoningDelta {
                    text: "Let me look".to_owned(),
                },
                AgentEvent::TextDelta {
                    text: "Done".to_owned(),
                },
                AgentEvent::Reasoning {
                    text: "Let me look at the file.".to_owned(),
                },
                AgentEvent::Message {
                    message: Message {
                        role: Role::Assistant,
                        text: "Done".to_owned(),
                    },
                },
                AgentEvent::Usage {
                    usage: Usage {
                        input_tokens: 104,
                        output_tokens: 20,
                        cached_input_tokens: 50,
                        cost_usd: Some(0.25),
                    },
                    context_window: Some(200_000),
                },
                AgentEvent::TurnCompleted,
            ]
        );
    }

    #[test]
    fn reports_cost_per_turn_not_the_running_total() {
        let result = |total| {
            format!(
                r#"{{"type":"result","subtype":"success","total_cost_usd":{total},"usage":{{}}}}"#
            )
        };
        let costs = |parser: &mut Parser| -> Vec<Option<f64>> {
            parse_all(parser, &format!("{}\n{}", result(0.5), result(0.75)))
                .into_iter()
                .filter_map(|event| match event {
                    AgentEvent::Usage { usage, .. } => Some(usage.cost_usd),
                    _ => None,
                })
                .collect()
        };

        assert_eq!(costs(&mut Parser::new(0.0)), [Some(0.5), Some(0.25)]);
        // A resumed total includes earlier runs: what Kira had recorded is not counted again,
        // and what it was missing is added to the first turn.
        assert_eq!(costs(&mut Parser::new(0.25)), [Some(0.25), Some(0.25)]);
        assert_eq!(costs(&mut Parser::new(0.0)), [Some(0.5), Some(0.25)]);
        // A total below what was recorded means the count started again.
        assert_eq!(costs(&mut Parser::new(2.0)), [Some(0.5), Some(0.25)]);
    }

    #[test]
    fn tells_that_a_request_is_tried_again() {
        let line = r#"{"type":"system","subtype":"api_retry","attempt":1,"max_retries":10,"retry_delay_ms":500,"error_status":529,"error":"overloaded","session_id":"s"}"#;

        assert_eq!(
            Parser::new(0.0).parse(line.as_bytes()),
            [AgentEvent::Retrying { reason: None }]
        );
    }

    #[test]
    fn turns_errors_into_failures() {
        let line = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["boom"]}"#;

        assert_eq!(
            Parser::new(0.0).parse(line.as_bytes()),
            vec![AgentEvent::Failed {
                message: "boom".to_owned()
            }]
        );
    }

    #[test]
    fn asks_for_permission_showing_the_whole_action() {
        let mut parser = Parser::new(0.0);
        let ask = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"echo hi\nrm -rf build"}}}"#;

        let events = parser.parse(ask.as_bytes());
        let [AgentEvent::PermissionRequested { request }] = events.as_slice() else {
            panic!("expected one request, got {events:?}");
        };
        assert_eq!(request.summary, "echo hi");
        assert!(request.detail.contains("rm -rf build"));
        assert_eq!(request.subagent, None);

        // Seen with the real CLI: a subagent's request names it in `agent_id`.
        let from_subagent = r#"{"type":"control_request","request_id":"r2","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"/a"},"agent_id":"ad47"}}"#;
        let events = parser.parse(from_subagent.as_bytes());
        let [AgentEvent::PermissionRequested { request }] = events.as_slice() else {
            panic!("expected one request, got {events:?}");
        };
        assert_eq!(request.subagent, Some(SubagentId::new("ad47")));

        let cancel = r#"{"type":"control_cancel_request","request_id":"r1"}"#;
        assert_eq!(
            parser.parse(cancel.as_bytes()),
            vec![AgentEvent::PermissionCancelled {
                id: PermissionId::new("r1")
            }]
        );
        assert!(parser.parse(cancel.as_bytes()).is_empty());
    }

    #[test]
    fn asks_the_users_questions_apart_from_permissions() {
        let mut parser = Parser::new(0.0);
        // Seen with the real CLI.
        let ask = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Color?","header":"Color","options":[{"label":"Red","description":"Warm"}],"multiSelect":false},{"question":"Fruits?","options":[],"multiSelect":true}]},"requires_user_interaction":true}}"#;

        let events = parser.parse(ask.as_bytes());
        let [AgentEvent::QuestionsAsked { request }] = events.as_slice() else {
            panic!("expected questions, got {events:?}");
        };
        assert!(request.blocking);
        assert_eq!(
            request.questions,
            [
                Question {
                    header: Some("Color".into()),
                    text: "Color?".into(),
                    options: vec![QuestionOption {
                        label: "Red".into(),
                        description: Some("Warm".into()),
                    }],
                    multiple: false,
                },
                Question {
                    header: None,
                    text: "Fruits?".into(),
                    options: Vec::new(),
                    multiple: true,
                },
            ]
        );

        let cancel = r#"{"type":"control_cancel_request","request_id":"r1"}"#;
        assert_eq!(
            parser.parse(cancel.as_bytes()),
            [AgentEvent::QuestionsCancelled {
                id: QuestionId::new("r1")
            }]
        );

        let unknown = r#"{"type":"control_request","request_id":"r2","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"other":1}}}"#;
        assert!(matches!(
            parser.parse(unknown.as_bytes()).as_slice(),
            [AgentEvent::PermissionRequested { .. }]
        ));
    }

    #[test]
    fn keeps_a_skills_instructions_out_of_the_conversation() {
        let mut parser = Parser::new(0.0);
        let events = parse_all(
            &mut parser,
            concat!(
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_9","name":"Skill","input":{"skill":"github"}}]},"parent_tool_use_id":null}"#,
                "\n",
                r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_9"}]},"parent_tool_use_id":null}"#,
                "\n",
                r#"{"type":"user","message":{"content":[{"type":"text","text":"Base directory for this skill: /x"}]},"parent_tool_use_id":null}"#,
                "\n",
                // Text of the user's role with no skill behind it is context, not a message.
                r#"{"type":"user","message":{"content":[{"type":"text","text":"<system-reminder>"}]},"parent_tool_use_id":null}"#,
            ),
        );

        assert!(
            !events
                .iter()
                .any(|event| matches!(event, AgentEvent::Message { .. }))
        );
        assert!(events.contains(&AgentEvent::ToolDetail {
            id: ToolCallId::new("toolu_9"),
            text: "Base directory for this skill: /x".to_owned(),
        }));
        let details = events
            .iter()
            .filter(|event| matches!(event, AgentEvent::ToolDetail { .. }))
            .count();
        assert_eq!(details, 1);
    }

    #[test]
    fn reports_the_context_of_each_request_not_the_turns_total() {
        let request = |input, created, read| {
            format!(
                r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"x"}}],"usage":{{"input_tokens":{input},"cache_creation_input_tokens":{created},"cache_read_input_tokens":{read},"output_tokens":5}}}},"parent_tool_use_id":null}}"#
            )
        };
        let mut parser = Parser::new(0.0);
        let sizes: Vec<u64> = parse_all(
            &mut parser,
            // Compaction makes the last request small again.
            &format!(
                "{}\n{}\n{}",
                request(3, 100, 900_000),
                request(3, 200, 950_000),
                request(3, 50, 12_000)
            ),
        )
        .into_iter()
        .filter_map(|event| match event {
            AgentEvent::ContextSize { tokens } => Some(tokens),
            _ => None,
        })
        .collect();

        assert_eq!(sizes, [900_103, 950_203, 12_053]);
    }

    #[test]
    fn tells_which_messages_were_read_and_whether_a_turn_follows() {
        let (first, second) = (prompt_uuid(41), prompt_uuid(42));
        assert_eq!(first.len(), 36);
        let mut parser = Parser::new(0.0);
        let events = parse_all(
            &mut parser,
            &[
                // The first piece of a reply, then one without the field.
                format!(
                    r#"{{"type":"stream_event","event":{{"type":"message_start"}},"parent_tool_use_id":null,"user_message_uuids":["{first}"]}}"#
                ),
                r#"{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"a"}},"parent_tool_use_id":null}"#.to_owned(),
                // Read between two tool calls. A UUID that is not Kira's is left out.
                format!(
                    r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"b"}}]}},"parent_tool_use_id":null,"user_message_uuids":["{first}","{second}","9b2f3c1e-0000-4000-8000-000000000001"]}}"#
                ),
                r#"{"type":"result","subtype":"success","queued_turn_count":1}"#.to_owned(),
                r#"{"type":"result","subtype":"success","queued_turn_count":0}"#.to_owned(),
            ]
            .join("\n"),
        );

        assert_eq!(
            events,
            vec![
                AgentEvent::PromptsRead { ids: vec![41] },
                AgentEvent::TextDelta {
                    text: "a".to_owned()
                },
                AgentEvent::PromptsRead { ids: vec![41, 42] },
                AgentEvent::Message {
                    message: Message {
                        role: Role::Assistant,
                        text: "b".to_owned(),
                    },
                },
                AgentEvent::TurnFollows,
                AgentEvent::TurnCompleted,
                AgentEvent::TurnCompleted,
            ]
        );
    }

    #[test]
    fn tells_that_a_message_was_read_before_the_turn_ends() {
        let events = parse_all(&mut Parser::new(0.0), QUEUED);

        let position = |wanted: &dyn Fn(&AgentEvent) -> bool| events.iter().position(wanted);
        let read =
            position(&|event| matches!(event, AgentEvent::PromptsRead { ids } if ids == &[2]));
        let last_tool = position(
            &|event| matches!(event, AgentEvent::ToolStarted { id, .. } if id.as_str() == "toolu_2"),
        );
        assert!(read.is_some() && read < last_tool, "{events:?}");
    }

    #[test]
    fn takes_nothing_but_the_id_from_a_replayed_message() {
        let mut parser = Parser::new(0.0);
        // A skill was loaded, so the next text of the user's role would be its instructions.
        parser.skill_call = Some(ToolCallId::new("toolu_1"));
        let line = format!(
            r#"{{"type":"user","message":{{"content":[{{"type":"text","text":"hello"}}]}},"parent_tool_use_id":null,"uuid":"{}","isReplay":true}}"#,
            prompt_uuid(7)
        );

        assert_eq!(
            parser.parse(line.as_bytes()),
            vec![AgentEvent::PromptsRead { ids: vec![7] }]
        );
    }

    #[test]
    fn ignores_what_it_does_not_know() {
        let mut parser = Parser::new(0.0);
        for line in [
            "not json",
            "",
            r#"{"type":"something_new","x":1}"#,
            r#"{"type":"system","subtype":"status","status":"requesting"}"#,
            r#"{"type":"user","message":{"content":"hello"},"parent_tool_use_id":null}"#,
        ] {
            assert!(parser.parse(line.as_bytes()).is_empty(), "{line}");
        }
    }
}
