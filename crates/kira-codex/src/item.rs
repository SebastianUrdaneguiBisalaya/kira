//! What the agent does in a turn, as the CLI describes it, and how Kira names it.

use std::{
    io,
    path::{Path, PathBuf},
};

use kira_core::{AgentEvent, ToolCallId, ToolKind};
use serde::Deserialize;
use serde_json::Value;

const SUMMARY_CHARS: usize = 200;
/// The most of a tool's output that is kept, to show when the user opens the call.
const OUTPUT_CHARS: usize = 8_000;

/// The folder of a session.
pub(crate) struct Folder {
    /// As the user chose it.
    given: PathBuf,
    /// With its links resolved, to compare paths safely.
    pub(crate) resolved: PathBuf,
}

impl Folder {
    /// Fails if the folder does not exist.
    pub(crate) fn new(given: PathBuf) -> io::Result<Self> {
        let resolved = given.canonicalize()?;
        Ok(Self { given, resolved })
    }

    /// A path as seen from the folder, or whole if it is outside. The agent uses either form.
    pub(crate) fn relative(&self, path: &str) -> String {
        [&self.given, &self.resolved]
            .into_iter()
            .find_map(|folder| Path::new(path).strip_prefix(folder).ok())
            .map_or_else(|| path.to_owned(), |path| path.display().to_string())
    }
}

/// A question inside a message.
#[derive(Deserialize)]
pub(crate) struct AskedQuestion {
    pub(crate) title: String,
    pub(crate) options: Option<Vec<String>>,
}

/// One thing in a turn. Unknown kinds are ignored, so a newer CLI does not break sessions.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Item {
    UserMessage {
        id: String,
        client_id: Option<String>,
        #[serde(default)]
        content: Vec<Input>,
    },
    AgentMessage {
        #[serde(default)]
        id: String,
        text: String,
        /// What the message asks. The agent does not wait: it reads the answers as a message.
        questions: Option<Vec<AskedQuestion>>,
    },
    Plan {
        text: String,
    },
    Reasoning {
        #[serde(default)]
        summary: Vec<String>,
        #[serde(default)]
        content: Vec<String>,
    },
    CommandExecution {
        id: String,
        command: String,
        status: String,
        exit_code: Option<i64>,
        aggregated_output: Option<String>,
        #[serde(default)]
        command_actions: Vec<CommandAction>,
    },
    FileChange {
        id: String,
        status: String,
        #[serde(default)]
        changes: Vec<FileChange>,
    },
    McpToolCall {
        id: String,
        server: String,
        tool: String,
        status: String,
        plugin_id: Option<String>,
        #[serde(default)]
        arguments: Value,
        result: Option<McpResult>,
        error: Option<McpError>,
    },
    WebSearch {
        id: String,
        #[serde(default)]
        query: String,
    },
    ImageView {
        id: String,
        path: String,
    },
    SubAgentActivity {
        kind: String,
        agent_thread_id: String,
        #[serde(default)]
        agent_path: String,
    },
    #[serde(other)]
    Other,
}

/// Part of a message of the user.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum Input {
    Skill {
        name: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub(crate) struct CommandAction {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    command: String,
    path: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct McpResult {
    #[serde(default)]
    content: Vec<McpContent>,
}

#[derive(Deserialize)]
struct McpContent {
    text: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct McpError {
    #[serde(default)]
    message: String,
}

/// A change in one file.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct FileChange {
    pub(crate) path: String,
    kind: ChangeKind,
    #[serde(default)]
    diff: String,
}

#[derive(Clone, Debug, Deserialize)]
struct ChangeKind {
    #[serde(rename = "type")]
    name: String,
    move_path: Option<String>,
}

impl FileChange {
    pub(crate) fn moved_to(&self) -> Option<&str> {
        self.kind.move_path.as_deref()
    }

    /// The whole change, never shortened.
    pub(crate) fn describe(&self) -> String {
        let moved = self
            .moved_to()
            .map(|path| format!(" -> {path}"))
            .unwrap_or_default();
        format!("{} {}{moved}\n{}", self.kind.name, self.path, self.diff)
    }
}

/// The start of a tool call, if the item is one.
pub(crate) fn started(item: &Item, folder: &Folder) -> Option<AgentEvent> {
    let (id, name, kind, summary) = match item {
        Item::CommandExecution {
            id,
            command,
            command_actions,
            ..
        } => {
            // Without the shell that wraps it, when the CLI understood it.
            let summary = match command_actions.as_slice() {
                [only] if !only.command.is_empty() => only.command.as_str(),
                _ => without_shell(command),
            };
            match loaded_skill(command_actions) {
                Some(skill) => (id, "Skill".to_owned(), skill_kind(skill), skill.to_owned()),
                None => (
                    id,
                    "Shell".to_owned(),
                    ToolKind::Builtin,
                    summary.to_owned(),
                ),
            }
        }
        Item::FileChange { id, changes, .. } => {
            let files: Vec<_> = changes
                .iter()
                .map(|change| folder.relative(&change.path))
                .collect();
            (id, "Edit".to_owned(), ToolKind::Builtin, files.join(", "))
        }
        Item::McpToolCall {
            id,
            server,
            tool,
            plugin_id,
            arguments,
            ..
        } => (
            id,
            format!("mcp__{server}__{tool}"),
            ToolKind::Mcp {
                server: server.clone(),
                tool: tool.clone(),
                plugin: plugin_id.as_deref().map(plugin_name),
            },
            match arguments {
                Value::Null => String::new(),
                arguments => arguments.to_string(),
            },
        ),
        Item::WebSearch { id, query } => {
            (id, "WebSearch".to_owned(), ToolKind::Builtin, query.clone())
        }
        Item::ImageView { id, path } => (
            id,
            "ViewImage".to_owned(),
            ToolKind::Builtin,
            folder.relative(path),
        ),
        _ => return None,
    };
    Some(AgentEvent::ToolStarted {
        id: ToolCallId::new(id),
        name,
        kind,
        summary: one_line(&summary),
    })
}

/// The end of a tool call: what it returned, if there is something to show, and how it went.
pub(crate) fn finished(item: Item) -> Vec<AgentEvent> {
    let (id, success, detail) = match item {
        Item::CommandExecution {
            id,
            status,
            exit_code,
            aggregated_output,
            ..
        } => {
            let success = status == "completed" && exit_code.is_none_or(|code| code == 0);
            let output = aggregated_output.filter(|output| !output.trim().is_empty());
            (id, success, output)
        }
        Item::FileChange {
            id,
            status,
            changes,
        } => {
            let changes: Vec<_> = changes.iter().map(FileChange::describe).collect();
            (id, status == "completed", Some(changes.join("\n\n")))
        }
        Item::McpToolCall {
            id,
            status,
            result,
            error,
            ..
        } => {
            let text = match (result, error) {
                (_, Some(error)) => error.message,
                (Some(result), None) => {
                    let texts = result.content.into_iter().filter_map(|part| part.text);
                    texts.collect::<Vec<_>>().join("\n")
                }
                (None, None) => String::new(),
            };
            (id, status == "completed", Some(text))
        }
        Item::WebSearch { id, .. } | Item::ImageView { id, .. } => (id, true, None),
        _ => return Vec::new(),
    };
    let id = ToolCallId::new(id);
    let detail = detail
        .filter(|text| !text.is_empty())
        .map(|text| AgentEvent::ToolDetail {
            id: id.clone(),
            text: shorten(text, OUTPUT_CHARS),
        });
    detail
        .into_iter()
        .chain([AgentEvent::ToolFinished { id, success }])
        .collect()
}

/// The command inside `/bin/zsh -lc '...'`, or all of it if it is not that simple.
pub(crate) fn without_shell(command: &str) -> &str {
    command
        .split_once(" -lc '")
        .filter(|(shell, _)| !shell.contains(char::is_whitespace))
        .and_then(|(_, rest)| rest.strip_suffix('\''))
        .filter(|inner| !inner.contains('\''))
        .unwrap_or(command)
}

/// The agent loads a skill by reading its `SKILL.md`; the folder has the skill's name.
fn loaded_skill(actions: &[CommandAction]) -> Option<&str> {
    actions
        .iter()
        .filter(|action| action.kind == "read")
        .filter_map(|action| action.path.as_deref())
        .map(Path::new)
        .find(|path| path.file_name().is_some_and(|name| name == "SKILL.md"))
        .and_then(|path| path.parent()?.file_name()?.to_str())
}

/// A skill by its name, which is `plugin:skill` for a plugin's.
pub(crate) fn skill_kind(name: &str) -> ToolKind {
    let (plugin, name) = match name.split_once(':') {
        Some((plugin, name)) => (Some(plugin.to_owned()), name),
        None => (None, name),
    };
    ToolKind::Skill {
        name: name.to_owned(),
        plugin,
    }
}

/// A plugin's id is its name and, after an `@`, where it comes from.
fn plugin_name(id: &str) -> String {
    id.split('@').next().unwrap_or(id).to_owned()
}

/// Text for one line of the interface.
pub(crate) fn one_line(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    shorten(line, SUMMARY_CHARS)
}

fn shorten(mut text: String, chars: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(chars) {
        text.truncate(end);
        text.push('…');
    }
    text
}
