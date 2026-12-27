//! Dates as the CLIs write them.

/// Milliseconds since the Unix epoch of a date like `2026-12-27T19:50:00+00:00`. Fractions of a
/// second are dropped. `None` if it is not such a date.
pub fn epoch_millis(date: &str) -> Option<i64> {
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
