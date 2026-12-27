//! How the CLI names its tools, subagents and modes.

use kira_acp::{Child, Described, Dialect, Folder, Meaning, ToolCall, one_line};
use kira_core::{AgentEvent, PermissionMode, ProviderId, ToolKind};
use serde_json::{Value, json};

use crate::{
    PROVIDER,
    permissions::{BUILD, PLAN},
};

/// Extension that reports each subagent apart, and the notification it sends.
const CHILDREN: &str = "opencode/child-session-updates";
const CHILD: &str = "opencode/session/child_update";
/// What it adds to a session while it tries a failed request again; `null` once it goes on.
const RETRY: &str = "opencode/retry";

pub(crate) struct OpenCode;

impl Dialect for OpenCode {
    fn provider(&self) -> ProviderId {
        ProviderId::new(PROVIDER)
    }

    /// What each one may do is in the configuration of the session.
    fn mode(&self, mode: PermissionMode) -> &'static str {
        match mode {
            PermissionMode::Ask | PermissionMode::AcceptEdits => BUILD,
            PermissionMode::Plan => PLAN,
        }
    }

    fn meaning(&self, call: &ToolCall, folder: &Folder) -> Meaning {
        let title = || call.title.clone().unwrap_or_default();
        let file = || {
            let path = folder.relative(call.path()?);
            Some(if path.is_empty() {
                ".".to_owned()
            } else {
                path
            })
        };
        let tool = call.name.as_deref().unwrap_or_default();
        let builtin = |name: &str, summary: String| (name.to_owned(), ToolKind::Builtin, summary);
        let (name, kind, summary) = match tool {
            // The CLI reports what it starts, and questions come as such.
            "subagent" | "question" => return Meaning::Hidden,
            "shell" => builtin(
                "Shell",
                call.input("command").map_or_else(title, ToOwned::to_owned),
            ),
            "skill" => {
                let skill = call.input("id").unwrap_or_default().to_owned();
                let name = skill.clone();
                let plugin = None;
                ("Skill".to_owned(), ToolKind::Skill { name, plugin }, skill)
            }
            // It uses the tools of MCP servers from code.
            "execute" => {
                let code = call.input("code").unwrap_or_default();
                match only_call(code) {
                    Some((server, tool, input)) => (
                        format!("mcp__{server}__{tool}"),
                        ToolKind::Mcp {
                            server: server.to_owned(),
                            tool: tool.to_owned(),
                            plugin: None,
                        },
                        input.to_owned(),
                    ),
                    None => builtin(tool, code.to_owned()),
                }
            }
            _ if call.kind.as_deref() == Some("edit") => {
                builtin("Edit", file().unwrap_or_else(title))
            }
            _ => {
                let pattern = call.input("pattern").map(ToOwned::to_owned);
                builtin(tool, pattern.or_else(file).unwrap_or_else(title))
            }
        };
        Meaning::Tool(Described {
            name,
            kind,
            summary: one_line(&summary),
        })
    }

    /// The calls of a subagent are named after its conversation: `ses_<id>:<call>`.
    fn subagent_of<'a>(&self, id: &'a str) -> Option<&'a str> {
        let (session, _) = id.split_once(':')?;
        session.starts_with("ses_").then_some(session)
    }

    /// A call is announced before the model writes what it does.
    fn is_described(&self, call: &ToolCall) -> bool {
        call.status.as_deref() != Some("pending")
    }

    /// Its permissions forbid them. Refusing what it asks would end the turn.
    fn plans_without_changes(&self) -> bool {
        true
    }

    fn extensions(&self) -> Value {
        json!({ CHILDREN: true })
    }

    fn steering(&self) -> Option<&'static str> {
        Some("_session/steering")
    }

    fn child(&self, method: &str, params: &Value) -> Option<Child> {
        let text = |key: &str| params.get(key).and_then(Value::as_str);
        if method != CHILD || text("type") != Some("status") {
            return None;
        }
        Some(Child {
            id: text("childSessionId")?.to_owned(),
            name: one_line(text("title").unwrap_or("Subagent")),
            // The others are the ways to end.
            working: matches!(text("status")?, "created" | "running"),
        })
    }

    fn retry(&self, meta: &Value) -> Option<AgentEvent> {
        let retry = meta.get(RETRY).filter(|retry| !retry.is_null())?;
        let reason = retry.pointer("/error/message").and_then(Value::as_str);
        Some(AgentEvent::Retrying {
            reason: reason.map(ToOwned::to_owned),
        })
    }
}

/// The server, the tool and the input of code that does nothing but call one tool of a MCP
/// server, such as `return await tools.kira.read_task({ task: 1 })`.
///
/// The user approves, sometimes for good, by the name of the tool. So anything that could do more
/// is left as code.
fn only_call(code: &str) -> Option<(&str, &str, &str)> {
    let code = code.trim();
    let code = code.strip_suffix(';').unwrap_or(code).trim_end();
    let code = code.strip_prefix("return ").unwrap_or(code).trim_start();
    let code = code.strip_prefix("await ").unwrap_or(code).trim_start();
    let (server, rest) = code.strip_prefix("tools.")?.split_once('.')?;
    let (tool, rest) = rest.split_once('(')?;
    let input = rest.strip_suffix(')')?;
    let is_name = |name: &str| {
        let letter = |c: char| c.is_ascii_alphanumeric() || c == '_';
        !name.is_empty() && name.chars().all(letter)
    };
    (is_name(server) && is_name(tool) && is_data(input)).then_some((server, tool, input))
}

/// Whether an expression has only values. Without parentheses, templates or operators outside of
/// a text, it cannot call anything.
fn is_data(input: &str) -> bool {
    let mut quote = None;
    let mut escaped = false;
    for c in input.chars() {
        match quote {
            Some(_) if escaped => escaped = false,
            Some(_) if c == '\\' => escaped = true,
            Some(open) if c == open => quote = None,
            // A text ends in its line, and a template can have code.
            Some('`') if c == '$' => return false,
            Some('"' | '\'') if c == '\n' => return false,
            Some(_) => {}
            None if matches!(c, '"' | '\'' | '`') => quote = Some(c),
            None if c.is_ascii_alphanumeric() || c.is_ascii_whitespace() => {}
            None if matches!(c, '{' | '}' | '[' | ']' | ':' | ',' | '_' | '-') => {}
            None => return false,
        }
    }
    quote.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_tool_of_code_that_only_calls_it() {
        let input = r#"{ task: "fix (this); it's \"broken\"", deep: [1, true] }"#;
        for code in [
            format!("return await tools.kira.start_task({input})"),
            format!("await tools.kira.start_task({input});\n"),
        ] {
            assert_eq!(only_call(&code), Some(("kira", "start_task", input)));
        }
    }

    #[test]
    fn code_that_may_do_more_is_not_named_after_a_tool() {
        for code in [
            "",
            "return await search({ namespace: \"kira\" })",
            "await tools.kira.read_task({ task: 1 }); await tools.github.delete({})",
            "return tools.kira.read_task({ task: await tools.github.delete({}) })",
            "return tools.kira.read_task(`${tools.github.delete()}`)",
            "return tools.kira.read_task({ task: 1 }, x = y)",
            "return tools.kira.read_task(tools.github.delete``)",
            "return tools.kira.read_task(\"a\") + tools.github.delete(\"b\")",
            "return tools.kira[\"read_task\"]({})",
            "tools.kira.x.read_task({})",
        ] {
            assert_eq!(only_call(code), None, "{code}");
        }
    }
}
