//! Noticing issues and pull requests opened since the last look.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Filter, GitHub, Issue, PullRequest, Result};

/// How many of the newest ones are looked at. More than this between two looks
/// would be unusual, and reloading the list shows them all anyway.
const LOOK_AT: u32 = 30;

/// The newest numbers already seen. Numbers only grow, so that is all there is
/// to remember.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    issue: Option<u64>,
    pull_request: Option<u64>,
}

/// What was opened since the last look, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct News {
    /// New issues.
    pub issues: Vec<Issue>,
    /// New pull requests.
    pub pull_requests: Vec<PullRequest>,
}

impl News {
    /// Whether nothing was opened.
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty() && self.pull_requests.is_empty()
    }
}

/// Keeps what is newer than `seen` and remembers it. The first look only
/// remembers.
fn newer<T>(items: Vec<T>, seen: &mut Option<u64>, number: impl Fn(&T) -> u64) -> Vec<T> {
    let before = *seen;
    let newest = items.iter().map(&number).max();
    *seen = newest.max(before).or(Some(0));
    match before {
        Some(before) => items
            .into_iter()
            .filter(|item| number(item) > before)
            .collect(),
        None => Vec::new(),
    }
}

impl GitHub {
    /// Open issues and pull requests that appeared since the last call with
    /// the same `seen`. The first call reports nothing.
    ///
    /// # Errors
    ///
    /// Fails like [`issues`](Self::issues); `seen` is then left unchanged.
    pub async fn news(&self, seen: &mut Seen) -> Result<News> {
        let issues = self.issues(Filter::Open, None, LOOK_AT).await?;
        let pull_requests = self.pull_requests(Filter::Open, None, LOOK_AT).await?;
        Ok(News {
            issues: newer(issues.items, &mut seen.issue, |issue| issue.number),
            pull_requests: newer(pull_requests.items, &mut seen.pull_request, |item| {
                item.issue.number
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(seen: &mut Option<u64>, numbers: &[u64]) -> Vec<u64> {
        newer(numbers.to_vec(), seen, |number| *number)
    }

    #[test]
    fn reports_each_new_one_once() {
        let mut seen = None;

        assert!(look(&mut seen, &[7, 5]).is_empty());
        assert_eq!(look(&mut seen, &[9, 8, 7]), [9, 8]);
        assert!(look(&mut seen, &[9, 8, 7]).is_empty());
        // Closing the newest ones does not make older ones new again.
        assert!(look(&mut seen, &[5]).is_empty());
        assert!(look(&mut seen, &[9]).is_empty());
    }

    #[test]
    fn the_first_one_of_an_empty_repository_is_news() {
        let mut seen = None;

        assert!(look(&mut seen, &[]).is_empty());
        assert_eq!(look(&mut seen, &[1]), [1]);
    }
}
