//! Asks the CLI for the usage limits of the account, without sending a message to a model.

use std::path::Path;

use kira_core::{Error, Result, UsageLimit};
use serde::Deserialize;
use serde_json::json;

use crate::commands;

/// Asking happens often, so the user's hooks and MCP servers, which it does not need, stay off.
const ARGUMENTS: [&str; 3] = [
    "--strict-mcp-config",
    "--settings",
    r#"{"disableAllHooks":true}"#,
];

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
    limits(commands::ask(program, working_dir, &ARGUMENTS, &request).await?)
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

/// Milliseconds since the Unix epoch of a date like `2026-12-27T19:50:00+00:00`. Fractions of a
/// second are dropped.
fn epoch_millis(date: &str) -> Option<i64> {
    let number = |from: usize, to: usize| date.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let zone = date
        .get(19..)?
        .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = if zone == "Z" {
        0
    } else {
        let (hours, minutes) = zone.get(1..)?.split_once(':')?;
        let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
        match zone.as_bytes().first()? {
            b'+' => minutes,
            b'-' => -minutes,
            _ => return None,
        }
    };
    // Counting years from March leaves the leap day at the end of each one.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    /// Days from March 1 of year 0 to the Unix epoch.
    const EPOCH: i64 = 719_468;
    Some((((days - EPOCH) * 24 + hour) * 60 + minute - offset) * 60_000 + second * 1000)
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

    #[test]
    fn reads_dates_in_any_time_zone() {
        for (date, seconds) in [
            ("2027-01-01T17:00:00+00:00", 1_798_822_800),
            ("2027-01-01T12:00:00-05:00", 1_798_822_800),
            ("2024-02-29T23:59:59Z", 1_709_251_199),
            ("2024-03-01T00:00:00.123456Z", 1_709_251_200),
        ] {
            assert_eq!(epoch_millis(date), Some(seconds * 1000), "{date}");
        }
        for date in ["", "tomorrow", "2027-01-01", "2027-01-01T17:00:00"] {
            assert_eq!(epoch_millis(date), None, "{date}");
        }
    }
}
