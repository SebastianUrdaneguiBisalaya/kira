//! What Codex asks before acting, and how Kira answers.
//!
//! Sessions run in a read-only sandbox, so every change has to be asked for. That is what lets
//! Kira enforce its permission modes without trusting the agent.

use std::{
    collections::HashMap,
    path::{Component, Path},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use kira_core::{
    AgentEvent, PermissionDecision, PermissionId, PermissionMode, PermissionRequest, Question,
    QuestionId, QuestionOption, QuestionReply, QuestionRequest, SubagentId,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::item::{FileChange, Folder, one_line, without_shell};

/// Folders the agent must always ask to change: they decide what runs later.
const PROTECTED: [&str; 3] = [".git", ".codex", ".agents"];

/// How a request is answered.
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// A command or a file change.
    Decision,
    /// More access for the rest of the turn; what was asked for.
    Grant(Value),
    /// A tool of an MCP server.
    Mcp,
    /// Questions for the user; the CLI's id of each one, in order.
    Questions(Vec<String>),
}

/// A request waiting for the user.
#[derive(Clone, Debug)]
struct Waiting {
    /// As the CLI numbered it.
    rpc_id: Value,
    shape: Shape,
}

impl Waiting {
    fn answer(&self, allow: bool) -> Value {
        let result = match &self.shape {
            Shape::Decision => json!({ "decision": if allow { "accept" } else { "decline" } }),
            Shape::Grant(asked) if allow => json!({ "permissions": asked, "scope": "turn" }),
            Shape::Grant(_) => json!({ "permissions": {}, "scope": "turn" }),
            Shape::Mcp if allow => json!({ "action": "accept", "content": {}, "_meta": null }),
            Shape::Mcp => json!({ "action": "decline", "content": null, "_meta": null }),
            // Not something to allow: without answers.
            Shape::Questions(_) => json!({ "answers": {} }),
        };
        json!({ "id": self.rpc_id, "result": result })
    }

    fn reply(&self, questions: &[String], reply: &QuestionReply) -> Value {
        let answers = match reply {
            QuestionReply::Answered { answers } => answers.as_slice(),
            QuestionReply::Declined => &[],
        };
        let by_question: Map<_, _> = questions
            .iter()
            .zip(answers)
            .filter(|(_, answer)| !answer.is_empty())
            .map(|(id, answer)| (id.clone(), json!({ "answers": answer })))
            .collect();
        json!({ "id": self.rpc_id, "result": { "answers": by_question } })
    }
}

/// Requests waiting for the user, shared with whoever answers.
#[derive(Clone, Default)]
pub(crate) struct Pending(Arc<Mutex<HashMap<String, Waiting>>>);

impl Pending {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Waiting>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes a request and returns the message that answers it. `None` if it is not waiting.
    pub(crate) fn answer(&self, id: &PermissionId, decision: PermissionDecision) -> Option<Value> {
        let waiting = self.lock().remove(id.as_str())?;
        // The session manager has already turned "always" into a plain allow.
        Some(waiting.answer(decision != PermissionDecision::Deny))
    }

    /// Like [`answer`](Self::answer), for questions.
    pub(crate) fn reply(&self, id: &QuestionId, reply: &QuestionReply) -> Option<Value> {
        let waiting = self.lock().remove(id.as_str())?;
        let Shape::Questions(questions) = &waiting.shape else {
            return None;
        };
        Some(waiting.reply(questions, reply))
    }

    /// Forgets a request the CLI no longer needs answered. Returns the event that says so.
    pub(crate) fn withdraw(&self, rpc_id: &Value) -> Option<AgentEvent> {
        let mut pending = self.lock();
        let id = pending
            .iter()
            .find(|(_, waiting)| &waiting.rpc_id == rpc_id)
            .map(|(id, _)| id.clone())?;
        let waiting = pending.remove(&id)?;
        Some(match waiting.shape {
            Shape::Questions(_) => AgentEvent::QuestionsCancelled {
                id: QuestionId::new(id),
            },
            _ => AgentEvent::PermissionCancelled {
                id: PermissionId::new(id),
            },
        })
    }
}

/// What to do with a request.
#[derive(Debug, PartialEq)]
pub(crate) enum Verdict {
    /// The user decides.
    Ask(PermissionRequest),
    /// The user is asked something.
    Question(QuestionRequest),
    /// Already decided; the message that says so.
    Answer(Value),
}

#[derive(Deserialize)]
struct UserInput {
    questions: Vec<UserInputQuestion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserInputQuestion {
    id: String,
    header: Option<String>,
    question: String,
    #[serde(default)]
    is_secret: bool,
    options: Option<Vec<UserInputOption>>,
}

#[derive(Deserialize)]
struct UserInputOption {
    label: String,
    description: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Params {
    #[serde(default)]
    thread_id: String,
    item_id: Option<String>,
    turn_id: Option<String>,
    /// Everything, to show it.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// Decides on requests by the session's permission mode.
pub(crate) struct Approvals {
    pub(crate) mode: PermissionMode,
    pub(crate) folder: Folder,
    pub(crate) pending: Pending,
}

impl Approvals {
    /// Handles the request `method`. `changes` finds the files a file change touches.
    pub(crate) fn decide<'a>(
        &self,
        method: &str,
        rpc_id: Value,
        params: Value,
        main_thread: &str,
        changes: impl FnOnce(&str) -> Option<&'a [FileChange]>,
    ) -> Verdict {
        let unsupported = |rpc_id: &Value| {
            Verdict::Answer(json!({
                "id": rpc_id,
                "error": { "code": -32601, "message": "Kira does not support this request" },
            }))
        };
        let Ok(params) = serde_json::from_value::<Params>(params) else {
            return unsupported(&rpc_id);
        };
        let text = |key: &str| params.rest.get(key).and_then(Value::as_str);
        let item = params.item_id.as_deref().unwrap_or_default();

        let mut automatic = false;
        let (shape, tool, summary, detail) = match method {
            "item/commandExecution/requestApproval" => {
                let command = text("command");
                let summary = command
                    .map(without_shell)
                    .or_else(|| text("reason"))
                    .unwrap_or("network access");
                let tool = if command.is_some() {
                    "Shell"
                } else {
                    "Network"
                };
                (
                    Shape::Decision,
                    tool.to_owned(),
                    one_line(summary),
                    shown(&params.rest),
                )
            }
            "item/fileChange/requestApproval" => {
                let files = changes(item).unwrap_or_default();
                let more = shown(&params.rest);
                automatic = self.mode == PermissionMode::AcceptEdits
                    && params.rest.get("grantRoot").is_none_or(Value::is_null)
                    && !files.is_empty()
                    && files.iter().all(|file| self.is_plain_edit(file));
                let names: Vec<_> = files
                    .iter()
                    .map(|file| self.folder.relative(&file.path))
                    .collect();
                let mut detail: Vec<_> = files.iter().map(FileChange::describe).collect();
                if more != "{}" || files.is_empty() {
                    detail.push(more);
                }
                (
                    Shape::Decision,
                    "Edit".to_owned(),
                    one_line(&names.join(", ")),
                    detail.join("\n\n"),
                )
            }
            "item/permissions/requestApproval" => {
                let asked = params.rest.get("permissions").cloned().unwrap_or_default();
                (
                    // Absent and `null` differ in the answer.
                    Shape::Grant(without_nulls(asked)),
                    "Permissions".to_owned(),
                    one_line(text("reason").unwrap_or("more access")),
                    shown(&params.rest),
                )
            }
            "mcpServer/elicitation/request" => {
                let meta = params.rest.get("_meta");
                let field = |key| meta.and_then(|meta| meta.get(key));
                if field("codex_approval_kind").and_then(Value::as_str) != Some("mcp_tool_call") {
                    // A server that wants the user to fill in a form, which Kira does not show.
                    let refused = Waiting {
                        rpc_id,
                        shape: Shape::Mcp,
                    };
                    return Verdict::Answer(refused.answer(false));
                }
                let server = text("serverName").unwrap_or_default();
                let tool = field("tool_name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let input = field("tool_params").cloned().unwrap_or_default();
                (
                    Shape::Mcp,
                    format!("mcp__{server}__{tool}"),
                    one_line(text("message").unwrap_or(tool)),
                    format!("{input:#}"),
                )
            }
            "item/tool/requestUserInput" => return self.question(rpc_id, params, main_thread),
            _ => return unsupported(&rpc_id),
        };

        let shows_diff = method == "item/fileChange/requestApproval";
        let waiting = Waiting { rpc_id, shape };
        // Nothing should be asked while planning; if it is, the answer is no.
        if automatic || self.mode == PermissionMode::Plan {
            return Verdict::Answer(waiting.answer(automatic));
        }
        let id = self.wait(params.item_id.or(params.turn_id), waiting);
        Verdict::Ask(PermissionRequest {
            id: PermissionId::new(id),
            subagent: (params.thread_id != main_thread).then(|| SubagentId::new(params.thread_id)),
            tool,
            summary,
            detail,
            shows_diff,
        })
    }

    /// Keeps a request until the user answers. Returns its id.
    fn wait(&self, origin: Option<String>, waiting: Waiting) -> String {
        // The CLI numbers requests from zero each time it starts, so the number is not enough.
        let id = format!("{}:{}", origin.unwrap_or_default(), waiting.rpc_id);
        self.pending.lock().insert(id.clone(), waiting);
        id
    }

    fn question(&self, rpc_id: Value, params: Params, main_thread: &str) -> Verdict {
        let asked = serde_json::from_value::<UserInput>(Value::Object(params.rest));
        let asked = asked.map(|input| input.questions).unwrap_or_default();
        // Answers are kept in the history, where a secret must never be.
        if asked.is_empty() || asked.iter().any(|question| question.is_secret) {
            return Verdict::Answer(json!({ "id": rpc_id, "result": { "answers": {} } }));
        }
        let (ids, questions) = asked
            .into_iter()
            .map(|asked| {
                let options = asked.options.unwrap_or_default().into_iter();
                let question = Question {
                    header: asked.header,
                    text: asked.question,
                    options: options
                        .map(|option| QuestionOption {
                            label: option.label,
                            description: option.description,
                        })
                        .collect(),
                    multiple: false,
                };
                (asked.id, question)
            })
            .unzip();
        let shape = Shape::Questions(ids);
        let id = self.wait(params.item_id.or(params.turn_id), Waiting { rpc_id, shape });
        Verdict::Question(QuestionRequest {
            id: QuestionId::new(id),
            subagent: (params.thread_id != main_thread).then(|| SubagentId::new(params.thread_id)),
            blocking: true,
            questions,
        })
    }

    /// A change inside the session's folder that cannot make anything run by itself.
    fn is_plain_edit(&self, file: &FileChange) -> bool {
        let allowed = |path: &str| {
            let path = self.folder.resolved.join(path);
            // Resolved as far as it exists, so that a link cannot lead outside.
            let mut existing = path.as_path();
            let mut missing = Vec::new();
            let resolved = loop {
                // A link to nowhere exists but cannot be resolved.
                if existing.symlink_metadata().is_ok() {
                    break existing.canonicalize().ok();
                }
                let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else {
                    break None;
                };
                missing.push(name);
                existing = parent;
            };
            let Some(mut resolved) = resolved else {
                return false;
            };
            resolved.extend(missing.into_iter().rev());
            resolved
                .strip_prefix(&self.folder.resolved)
                .is_ok_and(is_unprotected)
        };
        allowed(&file.path) && file.moved_to().is_none_or(allowed)
    }
}

fn is_unprotected(path: &Path) -> bool {
    path.components().all(|part| match part {
        Component::Normal(name) => !PROTECTED
            .iter()
            .any(|protected| name.eq_ignore_ascii_case(protected)),
        _ => false,
    })
}

/// Everything asked for, except what only the CLI needs. Unknown fields are kept: the user must
/// see all they approve.
fn shown(params: &Map<String, Value>) -> String {
    const INTERNAL: [&str; 7] = [
        "kind",
        "startedAtMs",
        "environmentId",
        "commandActions",
        "availableDecisions",
        "proposedExecpolicyAmendment",
        "proposedNetworkPolicyAmendments",
    ];
    let kept: Map<_, _> = params
        .iter()
        .filter(|(key, value)| !value.is_null() && !INTERNAL.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    format!("{:#}", Value::Object(kept))
}

fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .into_iter()
            .filter(|(_, value)| !value.is_null())
            .collect(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use super::*;

    const EDIT: &str = "item/fileChange/requestApproval";
    const COMMAND: &str = "item/commandExecution/requestApproval";
    const PERMISSIONS: &str = "item/permissions/requestApproval";
    const MCP: &str = "mcpServer/elicitation/request";

    /// A folder with a repository in it, removed at the end.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            let root = std::env::temp_dir().join(format!("kira-codex-approval-{name}-{id}"));
            fs::create_dir_all(root.join("repo/src")).expect("folder");
            Self(root.canonicalize().expect("resolved"))
        }

        fn approvals(&self, mode: PermissionMode) -> Approvals {
            Approvals {
                mode,
                folder: Folder::new(self.0.join("repo")).expect("folder"),
                pending: Pending::default(),
            }
        }

        /// Whether an edit of `path` is approved without asking.
        fn is_automatic(&self, mode: PermissionMode, path: &str, moved: Option<&str>) -> bool {
            let approvals = self.approvals(mode);
            let files = [change(path, moved)];
            let params = json!({ "threadId": "main", "itemId": "e", "grantRoot": null });
            match approvals.decide(EDIT, 0.into(), params, "main", |_| Some(&files)) {
                Verdict::Ask(_) | Verdict::Question(_) => false,
                Verdict::Answer(answer) => {
                    assert_eq!(answer["result"]["decision"], "accept");
                    true
                }
            }
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn change(path: &str, moved: Option<&str>) -> FileChange {
        let kind = json!({ "type": "update", "move_path": moved });
        serde_json::from_value(json!({ "path": path, "kind": kind, "diff": "-one\n+two\n" }))
            .expect("change")
    }

    fn ask(approvals: &Approvals, method: &str, params: Value) -> PermissionRequest {
        match approvals.decide(method, 0.into(), params, "main", |_| None) {
            Verdict::Ask(request) => request,
            other => panic!("not asked: {other:?}"),
        }
    }

    #[test]
    fn only_edits_inside_the_project_are_automatic() {
        let folder = Temp::new("inside");
        let automatic = |path: &str| folder.is_automatic(PermissionMode::AcceptEdits, path, None);
        let absolute = folder.0.join("repo/src/new.rs").display().to_string();

        for inside in [
            "src/main.rs",
            "new/deep/file.rs",
            ".github/x.yml",
            &absolute,
        ] {
            assert!(automatic(inside), "{inside}");
        }
        for asked in [
            "../outside.rs",
            "src/../../outside.rs",
            "new/../../outside.rs",
            "/etc/hosts",
            ".git/hooks/pre-commit",
            ".GIT/config",
            "src/.git/config",
            ".codex/config.toml",
            ".agents/skills/x/SKILL.md",
        ] {
            assert!(!automatic(asked), "{asked}");
        }
        let moved = |to| folder.is_automatic(PermissionMode::AcceptEdits, "src/a.rs", Some(to));
        assert!(moved("src/b.rs"));
        assert!(!moved("../b.rs"));
        assert!(!folder.is_automatic(PermissionMode::Ask, "src/main.rs", None));
    }

    #[cfg(unix)]
    #[test]
    fn links_do_not_lead_outside() {
        let folder = Temp::new("links");
        let repo = folder.0.join("repo");
        fs::create_dir_all(folder.0.join("other")).expect("folder");
        std::os::unix::fs::symlink("../other", repo.join("link")).expect("link");
        std::os::unix::fs::symlink("../missing.txt", repo.join("dangling")).expect("link");

        for path in ["link/file.rs", "dangling"] {
            assert!(
                !folder.is_automatic(PermissionMode::AcceptEdits, path, None),
                "{path}"
            );
        }
    }

    #[test]
    fn edits_with_unknown_files_or_more_access_are_asked() {
        let folder = Temp::new("unknown");
        let approvals = folder.approvals(PermissionMode::AcceptEdits);
        let params = json!({ "threadId": "main", "itemId": "e" });
        ask(&approvals, EDIT, params);

        let files = [change("src/a.rs", None)];
        let params = json!({ "threadId": "main", "itemId": "e", "grantRoot": "/etc" });
        let verdict = approvals.decide(EDIT, 0.into(), params, "main", |_| Some(&files));
        let Verdict::Ask(request) = verdict else {
            panic!("approved by itself");
        };
        assert_eq!(request.summary, "src/a.rs");
        assert!(request.detail.contains("+two") && request.detail.contains("/etc"));
        assert!(request.shows_diff);
    }

    #[test]
    fn commands_are_asked_in_full_and_answered_once() {
        let folder = Temp::new("command");
        let approvals = folder.approvals(PermissionMode::AcceptEdits);
        let long = format!("echo {}; rm -rf /", "x".repeat(500));
        let params = json!({
            "threadId": "child", "itemId": "c", "command": long, "cwd": "/repo",
            "reason": "Needs to write", "startedAtMs": 1, "additional": "new field",
        });
        let request = ask(&approvals, COMMAND, params);

        assert_eq!(request.tool, "Shell");
        assert!(!request.shows_diff);
        assert_eq!(request.subagent, Some(SubagentId::new("child")));
        for shown in ["rm -rf /", "/repo", "Needs to write", "new field"] {
            assert!(request.detail.contains(shown), "{shown}");
        }
        assert!(!request.detail.contains("startedAtMs"));

        let answer = approvals
            .pending
            .answer(&request.id, PermissionDecision::Deny);
        let expected = json!({ "id": 0, "result": { "decision": "decline" } });
        assert_eq!(answer, Some(expected));
        let again = approvals
            .pending
            .answer(&request.id, PermissionDecision::Allow);
        assert_eq!(again, None);
    }

    #[test]
    fn more_access_is_granted_only_as_asked_and_for_the_turn() {
        let folder = Temp::new("access");
        let approvals = folder.approvals(PermissionMode::Ask);
        let params = json!({
            "threadId": "main", "itemId": "p",
            "permissions": { "network": { "enabled": true }, "fileSystem": null },
        });
        let answer = |decision| {
            let request = ask(&approvals, PERMISSIONS, params.clone());
            let answer = approvals.pending.answer(&request.id, decision);
            answer.expect("waiting")["result"].clone()
        };

        assert_eq!(
            answer(PermissionDecision::Allow),
            json!({ "permissions": { "network": { "enabled": true } }, "scope": "turn" })
        );
        assert_eq!(
            answer(PermissionDecision::Deny),
            json!({ "permissions": {}, "scope": "turn" })
        );
    }

    #[test]
    fn tools_of_mcp_servers_are_asked_and_forms_are_refused() {
        let folder = Temp::new("mcp");
        let approvals = folder.approvals(PermissionMode::AcceptEdits);
        let params = json!({
            "threadId": "main", "turnId": "t", "serverName": "probe", "mode": "form",
            "_meta": {
                "codex_approval_kind": "mcp_tool_call", "tool_name": "plain",
                "tool_params": { "value": 7 },
            },
            "message": "Allow the probe MCP server to run tool \"plain\"?",
        });
        let request = ask(&approvals, MCP, params);
        assert_eq!(request.tool, "mcp__probe__plain");
        assert!(request.detail.contains("\"value\": 7"));
        let answer = approvals
            .pending
            .answer(&request.id, PermissionDecision::Allow);
        assert_eq!(answer.expect("waiting")["result"]["action"], "accept");

        let form = json!({ "threadId": "main", "serverName": "probe", "message": "Your name?" });
        let verdict = approvals.decide(MCP, 1.into(), form, "main", |_| None);
        assert!(
            matches!(verdict, Verdict::Answer(answer) if answer["result"]["action"] == "decline")
        );
    }

    #[test]
    fn questions_are_asked_even_when_planning_but_never_for_secrets() {
        const ASK: &str = "item/tool/requestUserInput";
        let folder = Temp::new("questions");
        let approvals = folder.approvals(PermissionMode::Plan);
        let params = |secret: bool| {
            json!({
                "threadId": "main", "turnId": "t", "itemId": "i", "isBlocking": true,
                "questions": [
                    {
                        "id": "color", "header": "Color", "question": "Which color?",
                        "isOther": true, "isSecret": false,
                        "options": [{ "label": "Red", "description": "Warm" }],
                    },
                    {
                        "id": "name", "header": "Name", "question": "Which name?",
                        "isOther": false, "isSecret": secret, "options": null,
                    },
                ],
            })
        };
        let asked = || match approvals.decide(ASK, 7.into(), params(false), "main", |_| None) {
            Verdict::Question(request) => request,
            other => panic!("not asked: {other:?}"),
        };

        let request = asked();
        assert!(request.blocking);
        assert_eq!(request.subagent, None);
        assert_eq!(request.questions[0].text, "Which color?");
        assert_eq!(request.questions[0].options[0].label, "Red");
        assert!(request.questions[1].options.is_empty());
        let answers = vec![vec!["Red".to_owned()], Vec::new()];
        let reply = QuestionReply::Answered { answers };
        assert_eq!(
            approvals.pending.reply(&request.id, &reply),
            Some(json!({ "id": 7, "result": { "answers": { "color": { "answers": ["Red"] } } } }))
        );
        assert_eq!(approvals.pending.reply(&request.id, &reply), None);

        let request = asked();
        assert_eq!(
            approvals
                .pending
                .reply(&request.id, &QuestionReply::Declined),
            Some(json!({ "id": 7, "result": { "answers": {} } }))
        );

        let id = asked().id;
        assert_eq!(
            approvals.pending.withdraw(&7.into()),
            Some(AgentEvent::QuestionsCancelled { id })
        );

        let secret = approvals.decide(ASK, 8.into(), params(true), "main", |_| None);
        assert_eq!(
            secret,
            Verdict::Answer(json!({ "id": 8, "result": { "answers": {} } }))
        );
    }

    #[test]
    fn planning_refuses_and_unknown_requests_get_an_answer() {
        let folder = Temp::new("plan");
        let approvals = folder.approvals(PermissionMode::Plan);
        let command = json!({ "threadId": "main", "itemId": "c", "command": "touch a" });
        let refused = approvals.decide(COMMAND, 0.into(), command, "main", |_| None);
        assert!(
            matches!(refused, Verdict::Answer(answer) if answer["result"]["decision"] == "decline")
        );

        let unknown = approvals.decide("new/request", 1.into(), json!({}), "main", |_| None);
        assert!(matches!(unknown, Verdict::Answer(answer) if answer.get("error").is_some()));
    }
}
