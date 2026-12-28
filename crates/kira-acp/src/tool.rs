//! Tool calls as the protocol describes them.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use serde_json::Value;

const SUMMARY_CHARS: usize = 200;
/// The most of a tool's output that is kept, to show when the user opens the call.
const OUTPUT_CHARS: usize = 8_000;

/// The folder of a session.
#[derive(Clone, Debug)]
pub struct Folder {
    /// As the user chose it.
    given: PathBuf,
    /// With its links resolved.
    resolved: PathBuf,
}

impl Folder {
    /// The folder at `given`.
    ///
    /// # Errors
    ///
    /// Fails if it does not exist.
    pub fn new(given: PathBuf) -> io::Result<Self> {
        let resolved = given.canonicalize()?;
        Ok(Self { given, resolved })
    }

    /// A path as seen from the folder, or whole if it is outside. The agent uses either form.
    pub fn relative(&self, path: &str) -> String {
        [&self.given, &self.resolved]
            .into_iter()
            .find_map(|folder| Path::new(path).strip_prefix(folder).ok())
            .map_or_else(|| path.to_owned(), |path| path.display().to_string())
    }
}

/// A tool call. Updates bring only what changed, so everything but its id may be missing.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolCall {
    /// Identifier within the session.
    pub tool_call_id: String,
    /// Name of the tool. Not part of the protocol, but some CLIs send it.
    pub name: Option<String>,
    /// A description for the user.
    pub title: Option<String>,
    /// What it does, in the protocol's terms: `read`, `edit`, `execute`...
    pub kind: Option<String>,
    /// How far it is: `pending`, `in_progress`, `completed` or `failed`.
    pub status: Option<String>,
    /// What the tool receives.
    pub raw_input: Option<Value>,
    raw_output: Option<Value>,
    content: Option<Vec<Content>>,
    /// Files it works with.
    locations: Option<Vec<Location>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Content {
    #[serde(rename = "content")]
    Text { content: Block },
    Diff {
        path: String,
        old_text: Option<String>,
        #[serde(default)]
        new_text: String,
    },
    #[serde(other)]
    Other,
}

/// Part of a message. Only text is used.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Block {
    pub(crate) text: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct Location {
    path: String,
}

impl ToolCall {
    /// A text the tool receives.
    pub fn input(&self, key: &str) -> Option<&str> {
        self.raw_input.as_ref()?.get(key)?.as_str()
    }

    /// The first file it works with.
    pub fn path(&self) -> Option<&str> {
        let first = self.locations.as_ref()?.first()?;
        Some(&first.path)
    }

    /// Adds what an update brings.
    pub(crate) fn update(&mut self, newer: Self) {
        fn replace<T>(old: &mut Option<T>, new: Option<T>) {
            if new.is_some() {
                *old = new;
            }
        }
        replace(&mut self.name, newer.name);
        replace(&mut self.title, newer.title);
        replace(&mut self.kind, newer.kind);
        replace(&mut self.status, newer.status);
        replace(&mut self.raw_input, newer.raw_input);
        replace(&mut self.raw_output, newer.raw_output);
        replace(&mut self.content, newer.content);
        replace(&mut self.locations, newer.locations);
    }

    /// Whether it worked, once it ended.
    pub(crate) fn success(&self) -> Option<bool> {
        match self.status.as_deref()? {
            "completed" => Some(true),
            "failed" => Some(false),
            _ => None,
        }
    }

    /// Everything the user approves, never shortened.
    pub(crate) fn whole(&self) -> String {
        let input = self.raw_input.as_ref().filter(|input| !input.is_null());
        let mut parts: Vec<_> = input
            .map(|input| format!("{input:#}"))
            .into_iter()
            .collect();
        parts.extend(self.content.iter().flatten().filter_map(Content::shown));
        if parts.is_empty() {
            parts.extend(self.title.clone());
        }
        parts.join("\n\n")
    }

    /// Whether what the user approves shows an edit.
    pub(crate) fn has_diff(&self) -> bool {
        let mut content = self.content.iter().flatten();
        content.any(|content| matches!(content, Content::Diff { .. }))
    }

    /// What it returned or changed, kept short. `None` if there is nothing to show.
    pub(crate) fn output(&self) -> Option<String> {
        let shown: Vec<_> = self
            .content
            .iter()
            .flatten()
            .filter_map(Content::shown)
            .collect();
        let text = if shown.is_empty() {
            self.raw_output.as_ref()?.as_str()?.to_owned()
        } else {
            shown.join("\n\n")
        };
        (!text.trim().is_empty()).then(|| shorten(text, OUTPUT_CHARS))
    }
}

impl Content {
    fn shown(&self) -> Option<String> {
        match self {
            Self::Text { content } => content.text.clone(),
            Self::Diff {
                path,
                old_text,
                new_text,
            } => {
                let mut text = path.clone();
                write_diff(&mut text, old_text.as_deref().unwrap_or_default(), new_text);
                Some(text)
            }
            Self::Other => None,
        }
    }
}

/// Unchanged lines shown before and after a change.
const CONTEXT_LINES: usize = 3;

/// Appends the lines that change from `old` to `new`, with a few around them. Some CLIs send the
/// whole file on both sides, so what both share at the start and at the end is left out.
fn write_diff(text: &mut String, old: &str, new: &str) {
    let old: Vec<_> = old.lines().collect();
    let new: Vec<_> = new.lines().collect();
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let mut add = |mark: char, lines: &[&str]| {
        for line in lines {
            text.push('\n');
            text.push(mark);
            text.push_str(line);
        }
    };
    add(' ', &old[start.saturating_sub(CONTEXT_LINES)..start]);
    add('-', &old[start..old.len() - end]);
    add('+', &new[start..new.len() - end]);
    add(' ', &old[old.len() - end..][..end.min(CONTEXT_LINES)]);
}

/// Text for one line of the interface.
pub fn one_line(text: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::Content;

    #[test]
    fn a_diff_of_whole_files_shows_only_what_changes() {
        let diff = Content::Diff {
            path: "f".to_owned(),
            old_text: Some("a\nb\nc\nd\ne\nf\ng\nh\ni".to_owned()),
            new_text: "a\nb\nc\nd\nE\nf\ng\nh\ni".to_owned(),
        };
        assert_eq!(
            diff.shown().as_deref(),
            Some("f\n b\n c\n d\n-e\n+E\n f\n g\n h")
        );
    }
}
