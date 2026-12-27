//! Asks the CLI for the usage limits of the account, without sending a message to a model.

use std::path::Path;

use kira_core::{Error, Result, UsageLimit, epoch_millis};
use serde::Deserialize;
use serde_json::json;

use crate::commands;

/// The answer also describes the account; only the windows are read.
#[derive(Deserialize)]
struct Usage {
    /// False without a subscription, which has no windows.
    rate_limits_available: bool,
    /// Missing if the CLI could not read them.
    rate_limits: Option<Windows>,
}

#[derive(Deserialize)]
struct Windows {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    /// From 0 to 100, unlike in the events of a session.
    utilization: Option<f64>,
    /// An RFC 3339 date, also unlike in the events.
    resets_at: Option<String>,
}

/// The windows of the account, or none if it has no subscription.
pub(crate) async fn read(program: &Path, working_dir: &Path) -> Result<Vec<UsageLimit>> {
    let request = json!({ "subtype": "get_usage" });
    limits(commands::ask(program, working_dir, &commands::ALONE, &request).await?)
}

fn limits(usage: Usage) -> Result<Vec<UsageLimit>> {
    if !usage.rate_limits_available {
        return Ok(Vec::new());
    }
    let windows = usage
        .rate_limits
        .ok_or_else(|| Error::Protocol("the CLI did not say the usage limits".to_owned()))?;
    Ok([
        (5 * 60, windows.five_hour),
        (7 * 24 * 60, windows.seven_day),
    ]
    .into_iter()
    .filter_map(|(window_minutes, window)| {
        let window = window?;
        Some(UsageLimit {
            window_minutes,
            used_percent: window.utilization?,
            resets_at: window.resets_at.as_deref().and_then(epoch_millis),
        })
    })
    .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(answer: &str) -> Result<Vec<UsageLimit>> {
        limits(serde_json::from_str(answer).expect("parses"))
    }

    #[test]
    fn reads_the_windows_of_a_subscription() {
        let found = parse(
            r#"{"subscription_type":"pro","rate_limits_available":true,"rate_limits":{
                "five_hour":{"utilization":1,"resets_at":"1970-01-02T00:00:01.5+00:00"},
                "seven_day":{"utilization":12.5,"resets_at":null},"seven_day_opus":null}}"#,
        );

        let limit = |window_minutes, used_percent, resets_at| UsageLimit {
            window_minutes,
            used_percent,
            resets_at,
        };
        assert_eq!(
            found.expect("reads"),
            [limit(300, 1.0, Some(86_401_000)), limit(10_080, 12.5, None)]
        );
    }

    #[test]
    fn tells_an_account_without_limits_from_limits_that_could_not_be_read() {
        let none = parse(r#"{"rate_limits_available":false,"rate_limits":null}"#);
        assert_eq!(none.expect("reads"), []);
        assert!(parse(r#"{"rate_limits_available":true,"rate_limits":null}"#).is_err());
    }
}
