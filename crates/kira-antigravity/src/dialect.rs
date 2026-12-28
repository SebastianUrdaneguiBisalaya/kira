//! How the CLI names its tools, subagents and modes.

use std::path::Path;

use kira_acp::{Described, Dialect, Folder, Meaning, ToolCall, one_line};
use kira_core::{PermissionMode, ProviderId, ToolKind};
use serde_json::Value;

use crate::PROVIDER;

pub(crate) struct Antigravity;

impl Dialect for Antigravity {
    fn provider(&self) -> ProviderId {
        ProviderId::new(PROVIDER)
    }

    fn mode(&self, mode: PermissionMode) -> &'static str {
        match mode {
            PermissionMode::Ask => "default",
            // Asks before it edits outside the folder or in `.git`.
            PermissionMode::AcceptEdits => "accept-edits",
            PermissionMode::Plan => "plan",
        }
    }

    fn meaning(&self, call: &ToolCall, folder: &Folder) -> Meaning {
        let file = || call.path().map(|path| folder.relative(path));
        let title = || call.title.clone().unwrap_or_default();
        let tool = call.name.as_deref().unwrap_or_default();
        let (name, kind, summary) = match tool {
            "invoke_subagent" => {
                return Meaning::Subagent(one_line(call.input("Role").unwrap_or("Subagent")));
            }
            // It comes as a question.
            "ask_question" => return Meaning::Hidden,
            "run_command" => (
                "Shell".to_owned(),
                ToolKind::Builtin,
                call.input("CommandLine")
                    .map_or_else(title, ToOwned::to_owned),
            ),
            "call_mcp_tool" => {
                let server = call.input("ServerName").unwrap_or_default().to_owned();
                let tool = call.input("ToolName").unwrap_or_default().to_owned();
                let arguments = call
                    .raw_input
                    .as_ref()
                    .and_then(|input| input.get("Arguments"));
                (
                    format!("mcp__{server}__{tool}"),
                    ToolKind::Mcp {
                        server,
                        tool,
                        plugin: None,
                    },
                    arguments.map(Value::to_string).unwrap_or_default(),
                )
            }
            _ => match call.path().and_then(loaded_skill) {
                Some(skill) if call.kind.as_deref() == Some("read") => (
                    "Skill".to_owned(),
                    ToolKind::Skill {
                        name: skill.to_owned(),
                        plugin: None,
                    },
                    skill.to_owned(),
                ),
                _ if call.kind.as_deref() == Some("edit") => (
                    "Edit".to_owned(),
                    ToolKind::Builtin,
                    file().unwrap_or_else(title),
                ),
                _ => (
                    tool.to_owned(),
                    ToolKind::Builtin,
                    file().unwrap_or_else(title),
                ),
            },
        };
        Meaning::Tool(Described {
            name,
            kind,
            summary: one_line(&summary),
        })
    }

    /// It answers with an error, which would end the turn that is waiting.
    fn takes_prompts_while_asking(&self) -> bool {
        false
    }

    /// The calls of a subagent are named after it: `<subagent>:<call>`.
    fn subagent_of<'a>(&self, id: &'a str) -> Option<&'a str> {
        id.split_once(':').map(|(subagent, _)| subagent)
    }

    /// The agent writes its plans to a file of the CLI, out of the project, and only tells the
    /// user to review it.
    fn said(&self, call: &ToolCall) -> Option<String> {
        let about = call.raw_input.as_ref()?.get("ArtifactMetadata")?;
        let asks = |key: &str| about.get(key).and_then(Value::as_bool) == Some(true);
        let content = call.input("Content")?.trim();
        (asks("UserFacing") && asks("RequestFeedback") && !content.is_empty())
            .then(|| content.to_owned())
    }
}

/// The agent loads a skill by reading its `SKILL.md`; the folder has the skill's name.
fn loaded_skill(path: &str) -> Option<&str> {
    let path = Path::new(path);
    path.file_name().filter(|name| *name == "SKILL.md")?;
    path.parent()?.file_name()?.to_str()
}
