//! Starting work on a GitHub issue: its branch, its worktree and the message
//! that hands it to the agent.

use std::{ffi::OsStr, path::Path, time::Duration};

use serde::Deserialize;

use crate::{Error, GitHub, Issue, IssueDetail, ItemState, Repository, Result, run::Run};

/// Fetching a large repository for the first time is slow.
const FETCH_TIME_LIMIT: Duration = Duration::from_secs(5 * 60);
/// Words of the title kept in a branch name.
const MAX_WORDS: usize = 4;
const MAX_SLUG: usize = 40;
/// Conventional commit types accepted as a title prefix.
const TYPES: &[&str] = &[
    "feat", "fix", "docs", "refactor", "perf", "test", "chore", "ci", "build", "style",
];
/// Words that add nothing to a branch name, in English and Spanish.
const FILLER: &[&str] = &[
    "a", "an", "the", "of", "to", "for", "from", "with", "and", "or", "in", "on", "by", "its",
    "el", "la", "los", "las", "de", "del", "un", "una", "y", "o", "en", "con", "para", "por", "al",
];

/// What is needed to work on an issue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueWork {
    /// The issue's number.
    pub number: u64,
    /// The issue's title.
    pub title: String,
    /// New branch, `type/<number>-short-title`.
    pub branch: String,
    /// Default branch of the repository, which the new one starts from.
    pub base: String,
    /// The issue's title, link and text, for the agent.
    pub first_message: String,
}

impl GitHub {
    /// Reads an open issue and prepares the work on it.
    ///
    /// # Errors
    ///
    /// [`Error::IssueClosed`] if it is not open. Fails like
    /// [`issue`](Self::issue) otherwise.
    pub async fn issue_work(&self, number: u64) -> Result<IssueWork> {
        let detail = self.issue(number).await?;
        if detail.issue.state != ItemState::Open {
            return Err(Error::IssueClosed(number));
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct View {
            default_branch_ref: Ref,
        }
        #[derive(Deserialize)]
        struct Ref {
            name: String,
        }
        let view: View = self
            .query(["repo", "view", "--json=defaultBranchRef"])
            .await?;
        Ok(IssueWork {
            number,
            title: detail.issue.title.clone(),
            branch: branch_name(&detail.issue),
            base: view.default_branch_ref.name,
            first_message: first_message(&detail),
        })
    }
}

impl Repository {
    /// Fetches `origin` and creates a worktree in `path` on the issue's new
    /// branch, starting at the fetched default branch. The branch tracks
    /// nothing, so a push never goes to the default branch.
    ///
    /// # Errors
    ///
    /// [`Error::BranchExists`] if a local or remote branch is already named
    /// after the issue. Fails if `origin` cannot be fetched or the folder is
    /// not empty.
    pub async fn add_issue_worktree(&self, path: &Path, work: &IssueWork) -> Result<Repository> {
        self.check_branch_name(&work.branch).await?;
        self.check_branch_name(&work.base).await?;
        self.fetch_branches().await?;
        if let Some(existing) = self.issue_branch(work.number).await? {
            return Err(Error::BranchExists(existing));
        }
        let start = format!("refs/remotes/origin/{}", work.base);
        let args: [&OsStr; 8] = [
            "worktree".as_ref(),
            "add".as_ref(),
            "--no-track".as_ref(),
            "-b".as_ref(),
            work.branch.as_ref(),
            "--".as_ref(),
            path.as_os_str(),
            start.as_ref(),
        ];
        Run::git(&self.root, args).run().await?;
        Repository::open(path).await
    }

    /// Brings the branches of `origin` up to date, without touching the local ones.
    pub(crate) async fn fetch_branches(&self) -> Result<()> {
        let args = [
            "fetch",
            "--no-tags",
            "origin",
            "+refs/heads/*:refs/remotes/origin/*",
        ];
        Run::git(&self.root, args)
            .time_limit(FETCH_TIME_LIMIT)
            .run()
            .await?;
        Ok(())
    }

    /// A local or `origin` branch named `type/<number>-…`.
    async fn issue_branch(&self, number: u64) -> Result<Option<String>> {
        let args = [
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes/origin",
        ];
        let output = Run::git(&self.root, args).run().await?;
        let prefix = format!("{number}-");
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|name| {
                name.strip_prefix("refs/heads/")
                    .or_else(|| name.strip_prefix("refs/remotes/origin/"))
            })
            .find(|name| {
                name.split_once('/').is_some_and(|(_, rest)| {
                    !rest.contains('/') && (rest == number.to_string() || rest.starts_with(&prefix))
                })
            })
            .map(str::to_owned))
    }
}

/// `type/<number>-short-title`. The type comes from a conventional prefix in
/// the title, then from the labels, and is `feat` otherwise.
pub fn branch_name(issue: &Issue) -> String {
    let (prefix, rest) = match issue.title.split_once(':') {
        Some((prefix, rest)) => (Some(prefix.trim()), rest),
        None => (None, issue.title.as_str()),
    };
    let declared = prefix
        .map(|prefix| prefix.split(['(', '!']).next().unwrap_or_default())
        .and_then(|kind| TYPES.iter().find(|known| kind.eq_ignore_ascii_case(known)));
    let labelled = || {
        issue
            .labels
            .iter()
            .find_map(|label| match label.name.to_ascii_lowercase().as_str() {
                "bug" => Some("fix"),
                "documentation" => Some("docs"),
                _ => None,
            })
    };
    let (kind, words) = match declared {
        Some(kind) => (*kind, rest),
        None => (labelled().unwrap_or("feat"), issue.title.as_str()),
    };
    let slug = slug(words);
    if slug.is_empty() {
        format!("{kind}/{}", issue.number)
    } else {
        format!("{kind}/{}-{slug}", issue.number)
    }
}

/// A few lowercase ASCII words joined by dashes.
fn slug(text: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| match c.to_lowercase().next().unwrap_or(c) {
            'á' | 'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    let mut slug = String::new();
    let words = plain
        .split_whitespace()
        .filter(|word| !FILLER.contains(word))
        .take(MAX_WORDS);
    for word in words {
        if !slug.is_empty() && slug.len() + 1 + word.len() > MAX_SLUG {
            break;
        }
        if !slug.is_empty() {
            slug.push('-');
        }
        slug.push_str(word);
    }
    slug.truncate(MAX_SLUG);
    slug
}

/// The issue as the first message of the session.
pub fn first_message(detail: &IssueDetail) -> String {
    let issue = &detail.issue;
    let mut message = format!("# {} (#{})\n\n{}", issue.title, issue.number, issue.url);
    let body = detail.body.trim();
    if !body.is_empty() {
        message.push_str("\n\n");
        message.push_str(body);
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Label;

    fn issue(number: u64, title: &str, labels: &[&str]) -> Issue {
        Issue {
            number,
            title: title.to_owned(),
            state: ItemState::Open,
            author: None,
            labels: labels
                .iter()
                .map(|name| Label {
                    name: (*name).to_owned(),
                    color: String::new(),
                })
                .collect(),
            updated_at: String::new(),
            url: format!("https://github.com/o/r/issues/{number}"),
        }
    }

    #[test]
    fn names_branches_after_the_issue() {
        let cases = [
            (
                issue(
                    49,
                    "feat(sessions): start a session from a GitHub issue",
                    &[],
                ),
                "feat/49-start-session-github-issue",
            ),
            (
                issue(7, "Fix!: crash on quit", &["bug"]),
                "fix/7-crash-quit",
            ),
            (
                issue(8, "Crash when the window closes", &["bug"]),
                "fix/8-crash-when-window-closes",
            ),
            (
                issue(9, "Update the README", &["documentation"]),
                "docs/9-update-readme",
            ),
            (
                issue(10, "Añadir traducción al español", &[]),
                "feat/10-anadir-traduccion-espanol",
            ),
            (issue(11, "wip: 🚀 !!!", &[]), "feat/11-wip"),
            (issue(12, "🚀", &[]), "feat/12"),
            (
                issue(
                    13,
                    "supercalifragilisticexpialidocious-and-more-and-more words",
                    &[],
                ),
                "feat/13-supercalifragilisticexpialidocious-more",
            ),
        ];
        for (issue, expected) in cases {
            assert_eq!(branch_name(&issue), expected, "{}", issue.title);
        }
    }

    #[test]
    fn hands_over_title_link_and_text() {
        let mut detail = IssueDetail {
            issue: issue(5, "Add undo", &[]),
            body: "\n## Description\nUndo a turn.\n".into(),
            comments: Vec::new(),
        };
        assert_eq!(
            first_message(&detail),
            "# Add undo (#5)\n\nhttps://github.com/o/r/issues/5\n\n## Description\nUndo a turn."
        );

        detail.body.clear();
        assert_eq!(
            first_message(&detail),
            "# Add undo (#5)\n\nhttps://github.com/o/r/issues/5"
        );
    }
}
