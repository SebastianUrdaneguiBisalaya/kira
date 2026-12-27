//! Review of a session's changes by a guest agent.
//!
//! The reviewer is given the diff with its lines numbered and answers with a
//! list of findings, each tied to a file and lines.

use std::{collections::VecDeque, fmt::Write, sync::Arc};

use kira_core::{Prompt, ProviderId, SessionId};
use kira_git::Repository;
use kira_storage::AgentModel;
use serde::{Deserialize, Serialize};

use crate::{
    Error, Result, SessionManager,
    guest::{briefing_for, run},
};

/// Bytes of diff given to the reviewer. Files that do not fit are only named.
const MAX_DIFF: usize = 256 * 1024;
/// Findings kept of a review.
const MAX_FINDINGS: usize = 100;
/// Characters kept of each finding.
const MAX_COMMENT: usize = 4_000;

const REQUEST: &str = "Review the uncommitted changes below as a careful code reviewer. Report \
only real problems the changes add: bugs, security problems, data loss, missing cases. No \
praise, no style preferences. You may read other files of the folder for context.

Each file starts with `### path`. Each line has its number, its sign and its code: `+` was added, \
`-` was removed and a space means unchanged. Removed lines have the number of the old file, the \
others that of the new one.

End your answer with one JSON object and nothing after it:

{\"findings\": [{\"path\": \"src/a.rs\", \"line\": 12, \"endLine\": 14, \"removed\": false, \
\"comment\": \"What is wrong and how to fix it\"}]}

Use only paths and line numbers shown below, with `removed` true for lines with `-`. Write the \
comments in the language the user writes in. If there are no problems, `findings` is empty.";

/// What a reviewer found in the changes of a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Review {
    /// The problems, as the reviewer ordered them.
    pub findings: Vec<Finding>,
    /// The changes were too long, so the reviewer was not given all of them.
    pub partial: bool,
}

/// A problem in some lines of a changed file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Path of the file, as the reviewer wrote it.
    pub path: String,
    /// First line.
    pub line: u32,
    /// Last line; never before the first.
    #[serde(default)]
    pub end_line: u32,
    /// The lines are removed ones, numbered as in the old file.
    #[serde(default)]
    pub removed: bool,
    /// What is wrong.
    pub comment: String,
}

impl SessionManager {
    /// Asks another provider's agent to review the uncommitted changes of a
    /// session, without changing files, and waits for its findings. Nothing is
    /// added to the chat. `None` if it was stopped.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist, the provider is unknown, is the
    /// session's own, cannot run without changing files or lacks the effort, or
    /// the app is quitting. [`Error::Busy`] if a review is already running,
    /// [`Error::NothingToReview`] without changes in text files and
    /// [`Error::UnreadableReview`] if the answer has no findings in the
    /// expected form.
    pub async fn review(
        &self,
        id: &SessionId,
        agent: &ProviderId,
        chosen: AgentModel,
    ) -> Result<Option<Review>> {
        let record = self.shared.storage.session(id.clone()).await?;
        let driver = self.guest_driver(&record, agent, chosen.effort)?;
        let entered = self.enter(id, agent)?;
        let prepared = async {
            let (diff, partial) = changes(&record.working_dir).await?;
            let request = format!("{REQUEST}\n\n{diff}");
            let prompt: Prompt = briefing_for(self, &record, &request).await?.into();
            Ok((prompt, partial))
        };
        let (prompt, partial) = match prepared.await {
            Ok(prepared) => prepared,
            Err(error) => {
                self.shared.registry().guests.remove(&entered.session);
                return Err(error);
            }
        };

        let shared = Arc::clone(&self.shared);
        // On its own, so it ends well even if nobody waits for it anymore.
        let answered = tokio::spawn(async move {
            let outcome = run(&shared, &entered, driver.as_ref(), &record, chosen, &prompt).await;
            let text = entered.guest.take_answer();
            shared.registry().guests.remove(&entered.session);
            outcome.map(|completed| completed.then_some(text))
        });
        let Some(text) = answered.await.map_err(|_| Error::Interrupted)?? else {
            return Ok(None);
        };
        let findings = findings(&text).ok_or(Error::UnreadableReview)?;
        Ok(Some(Review { findings, partial }))
    }

    /// Stops the review of a session, if one is running.
    pub async fn stop_review(&self, id: &SessionId) {
        self.stop_guest(id).await;
    }
}

/// The uncommitted changes with their lines numbered, and whether some were
/// left out.
async fn changes(dir: &std::path::Path) -> Result<(String, bool)> {
    let repository = Repository::open(dir).await?;
    let status = repository.status().await?;
    let mut text = String::new();
    let mut partial = status.truncated;
    let mut omitted = Vec::new();
    for change in &status.changes {
        if text.len() >= MAX_DIFF {
            omitted.push(change.path.as_str());
            continue;
        }
        let diff = repository.diff(change).await?;
        let lines = numbered(&diff.text);
        // Binary files and changes of permissions have no lines.
        if lines.is_empty() {
            continue;
        }
        if diff.truncated || text.len() + lines.len() > MAX_DIFF {
            omitted.push(change.path.as_str());
            continue;
        }
        // Writing to a string cannot fail.
        let _ = write!(text, "### {}\n{lines}\n", change.path);
    }
    if text.is_empty() && omitted.is_empty() {
        return Err(Error::NothingToReview);
    }
    if !omitted.is_empty() {
        partial = true;
        text.push_str("These files changed too, but their diff is too long to show:\n");
        for path in omitted {
            let _ = writeln!(text, "- {path}");
        }
    }
    Ok((text, partial))
}

/// The lines of one file's patch, each with its number, sign and code.
fn numbered(patch: &str) -> String {
    let mut text = String::new();
    let (mut old, mut new) = (0_u32, 0_u32);
    let mut inside = false;
    for line in patch.lines() {
        if let Some(header) = line.strip_prefix("@@ ") {
            let start = |sign| {
                header
                    .split(' ')
                    .find_map(|range| range.strip_prefix(sign))
                    .and_then(|range: &str| range.split(',').next()?.parse().ok())
                    .unwrap_or(0)
            };
            (old, new) = (start('-'), start('+'));
            if inside {
                text.push_str("...\n");
            }
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        let counter = match line.as_bytes().first() {
            Some(b'-') => &mut old,
            Some(b'+') => &mut new,
            Some(b' ') => {
                old += 1;
                &mut new
            }
            // Such as "\ No newline at end of file".
            _ => continue,
        };
        // Writing to a string cannot fail.
        let _ = writeln!(text, "{counter:>5} {line}");
        *counter += 1;
    }
    text
}

/// The findings in an answer: the last object that has them, since the text
/// before it may quote the format. `None` if there is none.
fn findings(answer: &str) -> Option<Vec<Finding>> {
    #[derive(Deserialize)]
    struct Answer {
        findings: VecDeque<Finding>,
    }

    let mut found = answer.rmatch_indices('{').filter_map(|(start, _)| {
        let object = &answer[start..];
        // Skips the braces of the code around it.
        if !object[1..].trim_start().starts_with("\"findings\"") {
            return None;
        }
        serde_json::Deserializer::from_str(object)
            .into_iter::<Answer>()
            .next()?
            .ok()
    });
    let mut findings = Vec::from(found.next()?.findings);
    findings.truncate(MAX_FINDINGS);
    for finding in &mut findings {
        finding.end_line = finding.end_line.max(finding.line);
        if let Some((end, _)) = finding.comment.char_indices().nth(MAX_COMMENT) {
            finding.comment.truncate(end);
        }
    }
    findings.retain(|finding| !finding.comment.trim().is_empty());
    Some(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_the_lines_of_a_patch() {
        let patch = "diff --git a/x b/x\n--- a/x\n+++ b/x\n\
                     @@ -3,3 +3,3 @@ fn main() {\n a\n--- b\n+c\n d\n\
                     @@ -20 +20,2 @@\n e\n+f\n\\ No newline at end of file\n";

        assert_eq!(
            numbered(patch),
            "    3  a\n    4 --- b\n    4 +c\n    5  d\n...\n   20  e\n   21 +f\n"
        );
        assert_eq!(numbered("Binary files a/x and b/x differ\n"), "");
    }

    #[test]
    fn reads_the_findings_of_an_answer() {
        let answer = r#"The form is {"findings": []}. In `fn a() { [1] }` there is a bug.

```json
{ "findings": [
  {"path": "a.rs", "line": 4, "comment": "Off by one: `{`"},
  {"path": "b.rs", "line": 9, "endLine": 7, "removed": true, "comment": "Needed"},
  {"path": "b.rs", "line": 9, "comment": " "}
] }
```
"#;

        let found = findings(answer).expect("has findings");

        assert_eq!(found.len(), 2);
        assert_eq!((found[0].line, found[0].end_line), (4, 4));
        assert!(!found[0].removed);
        assert_eq!((found[1].line, found[1].end_line), (9, 9));
        assert!(found[1].removed);
        assert_eq!(findings(r#"{"findings": []}"#), Some(Vec::new()));
        assert_eq!(findings("All good."), None);
        // Cut halfway: better no review than half of one taken as whole.
        assert_eq!(findings(r#"{"findings": [{"path": "a.rs""#), None);
    }
}
