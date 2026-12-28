//! Asks the CLI for the usage limits of the account, without sending a message to a model.

use std::{path::Path, process::Stdio, time::Duration};

use kira_core::{Error, Result, UsageLimit, agent_command, epoch_millis};
use serde::Deserialize;
use tokio::time::timeout;

const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Deserialize)]
struct Answer {
    command: Command,
}

#[derive(Deserialize)]
struct Command {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    groups: Vec<Group>,
}

/// Models that share their limits.
#[derive(Deserialize)]
struct Group {
    #[serde(default)]
    buckets: Vec<Bucket>,
}

#[derive(Deserialize)]
struct Bucket {
    #[serde(default)]
    window: String,
    /// From 0 to 1.
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

/// The windows of the account, or none if it has none.
pub(crate) async fn read(program: &Path, dir: &Path) -> Result<Vec<UsageLimit>> {
    let mut command = agent_command(program, dir).await;
    command
        .args(["usage", "--json"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let output = timeout(TIMEOUT, command.output())
        .await
        .map_err(|_| Error::Timeout)??;
    limits(&output.stdout)
}

fn limits(answer: &[u8]) -> Result<Vec<UsageLimit>> {
    // What it said instead may describe the account.
    let answer: Answer = serde_json::from_slice(answer)
        .map_err(|_| Error::Protocol("the CLI did not say the usage limits".to_owned()))?;
    let mut limits: Vec<UsageLimit> = Vec::new();
    let groups = answer.command.data.groups.into_iter();
    for bucket in groups.flat_map(|group| group.buckets) {
        let Some((window_minutes, remaining)) =
            minutes(&bucket.window).zip(bucket.remaining_fraction)
        else {
            continue;
        };
        let limit = UsageLimit {
            window_minutes,
            used_percent: ((1.0 - remaining) * 100.0).clamp(0.0, 100.0),
            resets_at: bucket.reset_time.as_deref().and_then(epoch_millis),
        };
        let same = limits
            .iter_mut()
            .find(|known| known.window_minutes == window_minutes);
        match same {
            // Kira shows one limit per window: of several groups of models, the most used.
            Some(known) if known.used_percent < limit.used_percent => *known = limit,
            Some(_) => {}
            None => limits.push(limit),
        }
    }
    limits.sort_by_key(|limit| limit.window_minutes);
    Ok(limits)
}

/// The length of a window such as `weekly` or `5h`.
fn minutes(window: &str) -> Option<u32> {
    match window {
        "daily" => Some(24 * 60),
        "weekly" => Some(7 * 24 * 60),
        hours => hours
            .strip_suffix('h')?
            .parse::<u32>()
            .ok()?
            .checked_mul(60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_most_used_limit_of_each_window() {
        let answer = br#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[
            {"name":"A","buckets":[
                {"id":"a","window":"weekly","remaining_fraction":0.75,"reset_time":"1970-01-02T00:00:00Z"},
                {"id":"b","window":"5h","remaining_fraction":1},
                {"id":"c","window":"lunar","remaining_fraction":0}]},
            {"name":"B","buckets":[{"id":"d","window":"weekly","remaining_fraction":0.5}]}]}}}"#;
        let limit = |window_minutes, used_percent| UsageLimit {
            window_minutes,
            used_percent,
            resets_at: None,
        };
        assert_eq!(
            limits(answer).expect("reads"),
            [limit(300, 0.0), limit(10_080, 50.0)]
        );
    }

    #[test]
    fn does_not_repeat_what_the_cli_said_instead() {
        let error = limits(b"signed in as someone@example.com").expect_err("not limits");
        assert!(!error.to_string().contains('@'), "{error}");
    }
}
