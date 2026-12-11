//! Noticing issues and pull requests opened since the last look, and the
//! user's pull requests whose checks finished.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Check, CheckResult, Filter, GitHub, Issue, PullRequest, Result, github::PULL_REQUEST_FIELDS,
};

/// How many of the newest ones are looked at. More than this between two looks
/// would be unusual, and reloading the list shows them all anyway.
const LOOK_AT: u32 = 30;

/// What earlier looks found: the newest numbers, since numbers only grow, and
/// the check results already reported. `None` before the first look.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    issue: Option<u64>,
    pull_request: Option<u64>,
    checks: Option<HashMap<u64, Outcome>>,
}

/// A result of the checks of one commit.
type Outcome = (String, bool);

/// The checks of one of the user's pull requests finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FinishedChecks {
    /// The pull request.
    pub pull_request: PullRequest,
    /// Every check passed; otherwise at least one failed.
    pub passed: bool,
}

/// A pull request as listed with its checks.
#[derive(Deserialize)]
struct WithChecks {
    #[serde(flatten)]
    pull_request: PullRequest,
    #[serde(rename = "statusCheckRollup")]
    checks: Vec<Check>,
}

/// What was opened since the last look, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct News {
    /// New issues.
    pub issues: Vec<Issue>,
    /// New pull requests.
    pub pull_requests: Vec<PullRequest>,
    /// The user's open pull requests whose checks just finished.
    pub finished_checks: Vec<FinishedChecks>,
}

impl News {
    /// Whether there is nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty() && self.pull_requests.is_empty() && self.finished_checks.is_empty()
    }
}

/// Keeps the pull requests whose checks finished with a result not reported
/// yet, and remembers it. The first look only remembers, so opening the app
/// does not repeat old results. A new commit or a rerun with another outcome
/// is a new result.
fn finished(
    listed: Vec<WithChecks>,
    seen: &mut Option<HashMap<u64, Outcome>>,
) -> Vec<FinishedChecks> {
    let first = seen.is_none();
    let reported = seen.get_or_insert_default();
    // Bounded by the listed ones: closed pull requests are forgotten.
    reported.retain(|number, _| {
        listed
            .iter()
            .any(|item| item.pull_request.issue.number == *number)
    });
    let mut found = Vec::new();
    for item in listed {
        let results = item.checks.iter().map(|check| check.result);
        if item.checks.is_empty() || results.clone().any(|r| r == CheckResult::Pending) {
            continue;
        }
        let passed = results.into_iter().all(|r| r == CheckResult::Passed);
        let outcome = (item.pull_request.head_commit.clone(), passed);
        let number = item.pull_request.issue.number;
        if reported.get(&number) == Some(&outcome) {
            continue;
        }
        reported.insert(number, outcome);
        if !first {
            found.push(FinishedChecks {
                pull_request: item.pull_request,
                passed,
            });
        }
    }
    found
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
    /// the same `seen`, and the user's open pull requests whose checks
    /// finished since then. The first call reports nothing.
    ///
    /// # Errors
    ///
    /// Fails like [`issues`](Self::issues); `seen` is then left unchanged.
    pub async fn news(&self, seen: &mut Seen) -> Result<News> {
        let issues = self.issues(Filter::Open, None, LOOK_AT).await?;
        let pull_requests = self.pull_requests(Filter::Open, None, LOOK_AT).await?;
        let command = ["pr", "list", "--state=open", "--author=@me"];
        let fields = format!("{PULL_REQUEST_FIELDS},statusCheckRollup");
        let mine = self.list(&command, &fields, None, LOOK_AT).await?;
        Ok(News {
            finished_checks: finished(mine.items, &mut seen.checks),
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

    /// `(number, commit, results)` as `gh pr list` reports them.
    fn listed(items: &[(u64, &str, &[&str])]) -> Vec<WithChecks> {
        let items: Vec<_> = items
            .iter()
            .map(|(number, commit, results)| {
                let checks: Vec<_> = results
                    .iter()
                    .map(|r| serde_json::json!({"name": "ci", "status": "COMPLETED", "conclusion": r}))
                    .collect();
                serde_json::json!({
                    "number": number, "title": "t", "state": "OPEN", "author": {"login": "me"},
                    "labels": [], "updatedAt": "u", "url": "u", "isDraft": false,
                    "headRefName": "feat/x", "baseRefName": "main", "headRefOid": commit,
                    "statusCheckRollup": checks,
                })
            })
            .collect();
        serde_json::from_value(serde_json::Value::Array(items)).expect("parses")
    }

    fn report(
        seen: &mut Option<HashMap<u64, Outcome>>,
        items: &[(u64, &str, &[&str])],
    ) -> Vec<(u64, bool)> {
        finished(listed(items), seen)
            .into_iter()
            .map(|done| (done.pull_request.issue.number, done.passed))
            .collect()
    }

    #[test]
    fn reports_each_check_result_once() {
        let mut seen = None;

        // Results from before the app opened are not repeated.
        assert!(report(&mut seen, &[(1, "a", &["SUCCESS"]), (2, "b", &[""])]).is_empty());
        // Still running, then failed.
        assert!(
            report(
                &mut seen,
                &[(1, "a", &["SUCCESS"]), (2, "b", &["SUCCESS", ""])]
            )
            .is_empty()
        );
        let failed = [
            (1, "a", &["SUCCESS"][..]),
            (2, "b", &["SUCCESS", "FAILURE"][..]),
        ];
        assert_eq!(report(&mut seen, &failed), [(2, false)]);
        assert!(report(&mut seen, &failed).is_empty());
        // A rerun that passes, then a new commit that passes too.
        assert_eq!(
            report(&mut seen, &[(2, "b", &["SUCCESS", "SUCCESS"])]),
            [(2, true)]
        );
        assert!(report(&mut seen, &[(2, "c", &["SUCCESS", ""])]).is_empty());
        assert_eq!(
            report(&mut seen, &[(2, "c", &["SUCCESS", "SKIPPED"])]),
            [(2, true)]
        );
        // Without checks there is nothing to report.
        let open = [(2, "c", &["SUCCESS", "SKIPPED"][..]), (3, "d", &[][..])];
        assert!(report(&mut seen, &open).is_empty());
        // Pull request 1 was closed and forgotten.
        assert_eq!(
            seen.map(|s| s.into_keys().collect::<Vec<_>>()),
            Some(vec![2])
        );
    }

    #[test]
    fn the_first_one_of_an_empty_repository_is_news() {
        let mut seen = None;

        assert!(look(&mut seen, &[]).is_empty());
        assert_eq!(look(&mut seen, &[1]), [1]);
    }
}
