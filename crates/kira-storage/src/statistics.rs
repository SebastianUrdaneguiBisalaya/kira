//! Statistics of the history of use. Days and hours are those of the user's time zone.

use std::{
    collections::HashSet,
    time::{SystemTime, UNIX_EPOCH},
};

use kira_core::{ExtensionUse, ModelId, ProviderId, Usage};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, named_params, params};
use serde::{Deserialize, Serialize};

use crate::{Result, Storage, extensions::tool_from_row};

/// Projects, models and extensions named in the statistics. The rest of the projects and models
/// are added together, so the result is bounded and still adds up.
const NAMED: usize = 10;
/// Days of [`Activity`], today included.
const YEAR: usize = 365;
/// Milliseconds in a day.
const DAY: i64 = 24 * 60 * 60 * 1_000;

/// The time the statistics cover, up to now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum StatisticsRange {
    /// The last 24 hours, hour by hour.
    Day,
    /// The last 7 days.
    Week,
    /// The last 30 days.
    Month,
    /// The last 90 days.
    Quarter,
}

impl StatisticsRange {
    /// Periods it is divided in: hours in a day, days in the others.
    fn periods(self) -> u32 {
        match self {
            Self::Day => 24,
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
        }
    }

    /// How SQLite writes a period. Its text sorts by time.
    fn format(self) -> &'static str {
        match self {
            Self::Day => "%Y-%m-%dT%H:00",
            _ => "%Y-%m-%d",
        }
    }
}

/// What some turns spent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Spent {
    /// How many turns.
    pub turns: u64,
    /// Their tokens, and the cost of those that reported one.
    pub usage: Usage,
    /// Turns that reported no cost, so it is not the whole cost if there are any.
    pub turns_without_cost: u64,
}

impl Spent {
    fn add(&mut self, other: Self) {
        self.turns += other.turns;
        self.usage.add(other.usage);
        self.turns_without_cost += other.turns_without_cost;
    }

    /// Reads the columns of [`SPENT`].
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            turns: unsigned(row, "turns")?,
            usage: Usage {
                input_tokens: unsigned(row, "input")?,
                output_tokens: unsigned(row, "output")?,
                cached_input_tokens: unsigned(row, "cached")?,
                cost_usd: row.get("cost")?,
            },
            turns_without_cost: unsigned(row, "without_cost")?,
        })
    }
}

/// What a model spent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct ModelSpent {
    /// Its provider.
    pub provider: ProviderId,
    /// The model; `None` for the provider's models that are not named.
    pub model: Option<ModelId>,
    /// What it spent.
    pub spent: Spent,
}

/// What was spent in a project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct ProjectSpent {
    /// The project; `None` for all that are not named.
    pub project: Option<PastProject>,
    /// What was spent in it.
    pub spent: Spent,
}

/// A project as the history remembers it. Kira may have forgotten it since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct PastProject {
    /// Its latest name.
    pub name: String,
    /// Its folder.
    pub path: String,
}

/// An hour or a day of the statistics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Period {
    /// When it starts, in local time: `YYYY-MM-DD` for a day, `YYYY-MM-DDTHH:00` for an hour.
    pub start: String,
    /// What each model spent; empty if nothing was used.
    pub models: Vec<ModelSpent>,
}

/// An hour of the week.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct WeekHour {
    /// Day of the week, 0 for Sunday.
    pub weekday: u8,
    /// Hour, from 0 to 23.
    pub hour: u8,
    /// What the turns that ended in it spent.
    pub spent: Spent,
    /// Time they took, in milliseconds.
    pub worked_ms: u64,
}

/// How many turns ended in each way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct TurnResults {
    /// The agent finished them.
    pub completed: u64,
    /// They ended with an error.
    pub failed: u64,
    /// They were stopped.
    pub stopped: u64,
    /// From before it was recorded.
    pub unknown: u64,
}

/// How the agents were used during a range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    /// Everything spent.
    pub total: Spent,
    /// Part of the input served from the provider's cache, from 0 to 1. `None` without input.
    pub cached_share: Option<f64>,
    /// Time the agents worked, in milliseconds. Agents that work together add up.
    pub worked_ms: u64,
    /// Every period of the range, oldest first, also those without use.
    pub periods: Vec<Period>,
    /// What each model spent, most tokens first. Those not named go last.
    pub models: Vec<ModelSpent>,
    /// What was spent in each project, most tokens first. Those not named go last.
    pub projects: Vec<ProjectSpent>,
    /// The hours of the week with use.
    pub hours: Vec<WeekHour>,
    /// How the turns ended.
    pub results: TurnResults,
    /// Skills and MCP tools used most.
    pub extensions: Vec<ExtensionUse>,
}

/// A day of the year.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDay {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// What the turns that ended in it spent.
    pub spent: Spent,
    /// Time they took, in milliseconds.
    pub worked_ms: u64,
    /// From 0, without use, to 4, close to the day with the most.
    pub level: u8,
}

/// The turns of the last year.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct Activity {
    /// Turns of all the days.
    pub total: u64,
    /// Days in a row with use until today. A day that has none yet does not break it.
    pub streak: u32,
    /// Every day, oldest first.
    pub days: Vec<ActivityDay>,
}

fn unsigned(row: &Row<'_>, column: &str) -> rusqlite::Result<u64> {
    Ok(row.get::<_, i64>(column)?.unsigned_abs())
}

/// Aggregates read by [`Spent::from_row`].
const SPENT: &str = "COUNT(*) AS turns, COALESCE(SUM(input_tokens), 0) AS input,
    COALESCE(SUM(output_tokens), 0) AS output, COALESCE(SUM(cached_input_tokens), 0) AS cached,
    SUM(cost_usd) AS cost, COALESCE(SUM(cost_usd IS NULL), 0) AS without_cost";

/// Time the turns took, read as `worked`.
const WORKED: &str = "COALESCE(SUM(duration_ms), 0) AS worked";

/// Most tokens first.
const BY_TOKENS: &str = "input + output + cached DESC, turns DESC";

/// What time it is, and where. Tests choose both.
#[derive(Clone, Copy)]
struct Clock {
    /// Milliseconds since the Unix epoch.
    now: i64,
    /// Modifier that takes SQLite from UTC to local time. The system's knows when the clocks of
    /// each date changed.
    zone: &'static str,
}

impl Clock {
    fn system() -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        Self {
            now: now.map_or(0, |now| i64::try_from(now.as_millis()).unwrap_or(i64::MAX)),
            zone: "localtime",
        }
    }

    /// The last `count` days or hours, oldest first and the current one included.
    fn periods(
        self,
        connection: &Connection,
        range: Option<StatisticsRange>,
    ) -> Result<Vec<String>> {
        let count = range.map_or(YEAR as u32, StatisticsRange::periods);
        // Hours go back in absolute time and days in the calendar: not every day has 24 hours.
        let (hours, days) = match range {
            Some(StatisticsRange::Day) => (1, 0),
            _ => (0, 1),
        };
        let mut statement = connection.prepare_cached(
            "WITH RECURSIVE step(n) AS (
                SELECT ?1 - 1 UNION ALL SELECT n - 1 FROM step WHERE n > 0
             )
             SELECT strftime(?2, ?3 / 1000 - n * ?4 * 3600, 'unixepoch', ?5,
                             '-' || (n * ?6) || ' days')
             FROM step ORDER BY n DESC",
        )?;
        let format = range.map_or("%Y-%m-%d", StatisticsRange::format);
        let mut periods = statement
            .query_map(
                params![count, format, self.now, hours, self.zone, days],
                |row| row.get(0),
            )?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        // The hour that repeats when the clocks go back is one.
        periods.dedup();
        Ok(periods)
    }
}

/// The rows of a range, read with the index.
struct Window<'a> {
    connection: &'a Connection,
    clock: Clock,
    format: &'static str,
    /// Its periods, never empty.
    first: &'a str,
    last: &'a str,
    /// Before the range starts in any time zone.
    since: i64,
}

impl Window<'_> {
    /// Runs a query over `recent`, the rows of `table` in the range with their `period`.
    fn read<T>(
        &self,
        table: Table,
        query: &str,
        mut each: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let (table, time) = match table {
            Table::Turns => ("turn_history", "ended_at"),
            Table::Extensions => ("extension_history", "used_at"),
        };
        let sql = format!(
            "WITH recent AS (
                SELECT * FROM (
                    SELECT *, {time} AS time,
                           strftime(:format, {time} / 1000, 'unixepoch', :zone) AS period
                    FROM {table} WHERE {time} >= :since
                ) WHERE period BETWEEN :first AND :last
             ) {query}"
        );
        let mut statement = self.connection.prepare_cached(&sql)?;
        let mut values: Vec<(&str, &dyn ToSql)> = named_params! {
            ":format": self.format,
            ":zone": self.clock.zone,
            ":since": self.since,
            ":first": self.first,
            ":last": self.last,
        }
        .to_vec();
        let named = i64::try_from(NAMED).unwrap_or(i64::MAX);
        if query.contains(":named") {
            values.push((":named", &named));
        }
        let rows = statement.query_map(values.as_slice(), |row| each(row))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[derive(Clone, Copy)]
enum Table {
    Turns,
    Extensions,
}

/// Adds `spent` to the entry that `same` finds, or as a new one.
fn merge<T>(
    entries: &mut Vec<T>,
    new: T,
    same: impl Fn(&T) -> bool,
    spent: impl Fn(&mut T) -> &mut Spent,
) {
    let mut new = new;
    match entries.iter_mut().find(|entry| same(entry)) {
        Some(entry) => {
            let added = *spent(&mut new);
            spent(entry).add(added);
        }
        None => entries.push(new),
    }
}

fn add_model(models: &mut Vec<ModelSpent>, new: ModelSpent) {
    let (provider, model) = (new.provider.clone(), new.model.clone());
    merge(
        models,
        new,
        |entry| entry.provider == provider && entry.model == model,
        |entry| &mut entry.spent,
    );
}

fn model_from_row(row: &Row<'_>) -> rusqlite::Result<ModelSpent> {
    Ok(ModelSpent {
        provider: ProviderId::new(row.get::<_, String>("provider")?),
        model: Some(ModelId::new(row.get::<_, String>("model")?)),
        spent: Spent::from_row(row)?,
    })
}

fn statistics(connection: &Connection, clock: Clock, range: StatisticsRange) -> Result<Statistics> {
    let starts = clock.periods(connection, Some(range))?;
    let days = match range {
        StatisticsRange::Day => 1,
        _ => i64::from(range.periods()),
    };
    let window = Window {
        connection,
        clock,
        format: range.format(),
        first: starts.first().map_or("", String::as_str),
        last: starts.last().map_or("", String::as_str),
        since: clock.now - (days + 2) * DAY,
    };

    let mut models: Vec<ModelSpent> = Vec::new();
    let mut named: HashSet<(ProviderId, ModelId)> = HashSet::new();
    let query = format!(
        "SELECT provider, model, {SPENT} FROM recent GROUP BY provider, model
         ORDER BY {BY_TOKENS}, provider, model"
    );
    let mut total = Spent::default();
    let mut unnamed = Vec::new();
    for mut entry in window.read(Table::Turns, &query, model_from_row)? {
        total.add(entry.spent);
        if models.len() < NAMED {
            if let Some(model) = &entry.model {
                named.insert((entry.provider.clone(), model.clone()));
            }
            models.push(entry);
        } else {
            entry.model = None;
            add_model(&mut unnamed, entry);
        }
    }
    models.append(&mut unnamed);

    let mut periods: Vec<Period> = starts
        .iter()
        .map(|start| Period {
            start: start.clone(),
            models: Vec::new(),
        })
        .collect();
    let query = format!(
        "SELECT period, provider, model, {SPENT} FROM recent GROUP BY period, provider, model
         ORDER BY period, {BY_TOKENS}, provider, model"
    );
    window.read(Table::Turns, &query, |row| {
        let start: String = row.get("period")?;
        let mut entry = model_from_row(row)?;
        let key = entry
            .model
            .take()
            .map(|model| (entry.provider.clone(), model));
        entry.model = key
            .filter(|key| named.contains(key))
            .map(|(_, model)| model);
        // Sorted, as their text sorts by time.
        if let Ok(index) = starts.binary_search(&start) {
            add_model(&mut periods[index].models, entry);
        }
        Ok(())
    })?;

    // The bare columns are those of the row with the latest time.
    let query = format!(
        "SELECT project_name, project_path, MAX(time), {SPENT} FROM recent GROUP BY project_path
         ORDER BY {BY_TOKENS}, project_path"
    );
    let mut projects: Vec<ProjectSpent> = Vec::new();
    window.read(Table::Turns, &query, |row| {
        let spent = Spent::from_row(row)?;
        let project = if projects.len() < NAMED {
            Some(PastProject {
                name: row.get("project_name")?,
                path: row.get("project_path")?,
            })
        } else {
            None
        };
        let is_named = project.is_some();
        merge(
            &mut projects,
            ProjectSpent { project, spent },
            |entry| !is_named && entry.project.is_none(),
            |entry| &mut entry.spent,
        );
        Ok(())
    })?;

    let query = format!(
        "SELECT CAST(strftime('%w', time / 1000, 'unixepoch', :zone) AS INTEGER) AS weekday,
                CAST(strftime('%H', time / 1000, 'unixepoch', :zone) AS INTEGER) AS hour,
                {SPENT}, {WORKED}
         FROM recent GROUP BY 1, 2 ORDER BY 1, 2"
    );
    let hours = window.read(Table::Turns, &query, |row| {
        Ok(WeekHour {
            weekday: row.get("weekday")?,
            hour: row.get("hour")?,
            spent: Spent::from_row(row)?,
            worked_ms: unsigned(row, "worked")?,
        })
    })?;

    let summary = window.read(
        Table::Turns,
        "SELECT COALESCE(SUM(duration_ms), 0) AS worked,
                COALESCE(SUM(result = 'completed'), 0) AS completed,
                COALESCE(SUM(result = 'failed'), 0) AS failed,
                COALESCE(SUM(result = 'stopped'), 0) AS stopped,
                COALESCE(SUM(result IS NULL), 0) AS unknown
         FROM recent",
        |row| {
            let results = TurnResults {
                completed: unsigned(row, "completed")?,
                failed: unsigned(row, "failed")?,
                stopped: unsigned(row, "stopped")?,
                unknown: unsigned(row, "unknown")?,
            };
            Ok((unsigned(row, "worked")?, results))
        },
    )?;
    let (worked_ms, results) = summary.into_iter().next().unwrap_or_default();

    let extensions = window.read(
        Table::Extensions,
        "SELECT kind, name, server, plugin, SUM(count) AS used FROM recent
         GROUP BY kind, name, server, plugin
         ORDER BY used DESC, kind, name, server, plugin LIMIT :named",
        |row| {
            Ok(ExtensionUse {
                tool: tool_from_row(row)?,
                count: u32::try_from(row.get::<_, i64>("used")?).unwrap_or(u32::MAX),
            })
        },
    )?;

    let read = total.usage.input_tokens + total.usage.cached_input_tokens;
    Ok(Statistics {
        total,
        // Far below where a float loses whole tokens that matter.
        cached_share: (read > 0).then(|| total.usage.cached_input_tokens as f64 / read as f64),
        worked_ms,
        periods,
        models,
        projects,
        hours,
        results,
        extensions,
    })
}

fn activity(connection: &Connection, clock: Clock) -> Result<Activity> {
    let dates = clock.periods(connection, None)?;
    let window = Window {
        connection,
        clock,
        format: "%Y-%m-%d",
        first: dates.first().map_or("", String::as_str),
        last: dates.last().map_or("", String::as_str),
        since: clock.now - (YEAR as i64 + 2) * DAY,
    };
    let mut used = vec![(Spent::default(), 0); dates.len()];
    let query = format!("SELECT period, {SPENT}, {WORKED} FROM recent GROUP BY period");
    window.read(Table::Turns, &query, |row| {
        if let Ok(index) = dates.binary_search(&row.get("period")?) {
            used[index] = (Spent::from_row(row)?, unsigned(row, "worked")?);
        }
        Ok(())
    })?;
    let turns = || used.iter().map(|(spent, _)| spent.turns);
    let most = turns().max().unwrap_or(0);
    let total = turns().sum();
    let days = dates.into_iter().zip(used);
    Ok(Activity {
        total,
        streak: streak(connection, clock)?,
        days: days
            .map(|(date, (spent, worked_ms))| ActivityDay {
                date,
                spent,
                worked_ms,
                level: level(spent.turns, most),
            })
            .collect(),
    })
}

/// The quarter of the busiest day that a day reaches, or 0 without use.
fn level(turns: u64, most: u64) -> u8 {
    if turns == 0 {
        return 0;
    }
    u8::try_from((turns * 4).div_ceil(most.max(1))).map_or(4, |level| level.min(4))
}

fn streak(connection: &Connection, clock: Clock) -> Result<u32> {
    // From the latest turn back, stopping at the first gap: nothing older is read.
    let mut latest = connection.prepare_cached(
        "SELECT CAST(julianday(date(ended_at / 1000, 'unixepoch', ?1)) AS INTEGER), ended_at
         FROM turn_history WHERE ended_at < ?2 ORDER BY ended_at DESC LIMIT 1",
    )?;
    let today: i64 = connection.query_row(
        "SELECT CAST(julianday(date(?1 / 1000, 'unixepoch', ?2)) AS INTEGER)",
        params![clock.now, clock.zone],
        |row| row.get(0),
    )?;
    let mut streak = 0;
    let mut expected = today;
    let mut before = clock.now + 1;
    loop {
        let found: Option<(i64, i64)> = latest
            .query_row(params![clock.zone, before], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        let Some((day, ended_at)) = found else {
            return Ok(streak);
        };
        before = ended_at;
        if day > expected {
            // Another turn of a day already counted.
            continue;
        }
        if day == expected {
            streak += 1;
            expected -= 1;
        } else if streak == 0 && expected == today && day == today - 1 {
            streak = 1;
            expected = today - 2;
        } else {
            return Ok(streak);
        }
    }
}

impl Storage {
    /// How the agents were used during a range, in every project.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn statistics(&self, range: StatisticsRange) -> Result<Statistics> {
        self.run(move |connection| statistics(connection, Clock::system(), range))
            .await
    }

    /// What was spent each day of the last year, and the current streak.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn activity(&self) -> Result<Activity> {
        self.run(|connection| activity(connection, Clock::system()))
            .await
    }
}

#[cfg(test)]
mod tests {
    use kira_core::ToolKind;

    use super::*;

    /// Saturday 2026-12-26, 02:30 in UTC and still Friday at 21:30 five hours behind.
    const NOW: i64 = 1_798_252_200_000;
    const HOUR: i64 = 60 * 60 * 1_000;
    const BEHIND: Clock = Clock {
        now: NOW,
        zone: "-5 hours",
    };

    /// A turn as written to the history.
    #[derive(Clone, Copy)]
    struct Past {
        ago: i64,
        project: &'static str,
        model: &'static str,
        tokens: i64,
        cost: Option<f64>,
        result: Option<&'static str>,
    }

    const PAST: Past = Past {
        ago: 0,
        project: "code",
        model: "m",
        tokens: 1,
        cost: None,
        result: Some("completed"),
    };

    /// Reads from a history with these turns.
    async fn read<T: Send + 'static>(
        turns: Vec<Past>,
        read: impl FnOnce(&Connection) -> Result<T> + Send + 'static,
    ) -> T {
        let storage = Storage::open_in_memory().await.expect("opens");
        let done = storage.run(move |connection| {
            for turn in turns {
                connection.execute(
                    "INSERT INTO turn_history
                        (project_name, project_path, provider, model, input_tokens,
                         output_tokens, cached_input_tokens, cost_usd, duration_ms, result,
                         ended_at)
                     VALUES (?1, '/' || ?1, 'p', ?2, ?3, 0, ?3 * 3, ?4, 100, ?5, ?6)",
                    params![
                        turn.project,
                        turn.model,
                        turn.tokens,
                        turn.cost,
                        turn.result,
                        NOW - turn.ago
                    ],
                )?;
            }
            read(connection)
        });
        done.await.expect("reads")
    }

    fn turns_by_period(statistics: &Statistics) -> Vec<(&str, u64)> {
        let used = statistics.periods.iter().filter(|p| !p.models.is_empty());
        used.map(|period| {
            let turns = period.models.iter().map(|model| model.spent.turns).sum();
            (period.start.as_str(), turns)
        })
        .collect()
    }

    #[tokio::test]
    async fn days_are_those_of_the_time_zone() {
        let turns = [0, 21 * HOUR, 22 * HOUR, 6 * DAY, 7 * DAY];
        let turns: Vec<Past> = turns.map(|ago| Past { ago, ..PAST }).into();

        let (behind, utc) = read(turns, |connection| {
            let utc = Clock {
                zone: "+0 hours",
                ..BEHIND
            };
            Ok((
                statistics(connection, BEHIND, StatisticsRange::Week)?,
                statistics(connection, utc, StatisticsRange::Week)?,
            ))
        })
        .await;

        assert_eq!(behind.periods.len(), 7);
        assert_eq!(
            turns_by_period(&behind),
            [("2026-12-19", 1), ("2026-12-24", 1), ("2026-12-25", 2)]
        );
        assert_eq!(
            turns_by_period(&utc),
            [("2026-12-20", 1), ("2026-12-25", 2), ("2026-12-26", 1)]
        );
        let hour = |hour: &WeekHour| (hour.weekday, hour.hour, hour.spent.turns, hour.worked_ms);
        assert!(
            behind
                .hours
                .iter()
                .any(|item| hour(item) == (5, 21, 1, 100))
        );
    }

    #[tokio::test]
    async fn a_day_is_divided_in_hours() {
        let turns = [0, 23 * HOUR, 24 * HOUR];
        let turns = turns.map(|ago| Past { ago, ..PAST }).into();

        let day = read(turns, |connection| {
            statistics(connection, BEHIND, StatisticsRange::Day)
        })
        .await;

        assert_eq!(day.periods.len(), 24);
        assert_eq!(
            turns_by_period(&day),
            [("2026-12-24T22:00", 1), ("2026-12-25T21:00", 1)]
        );
        assert_eq!(day.total.turns, 2);
    }

    #[tokio::test]
    async fn adds_up_what_was_spent() {
        let turns = vec![
            Past {
                tokens: 10,
                cost: Some(0.5),
                ..PAST
            },
            Past {
                result: Some("failed"),
                ..PAST
            },
            Past {
                project: "other",
                model: "big",
                tokens: 100,
                cost: Some(0.25),
                result: Some("stopped"),
                ..PAST
            },
            Past {
                result: None,
                ..PAST
            },
        ];

        let found = read(turns, |connection| {
            statistics(connection, BEHIND, StatisticsRange::Quarter)
        })
        .await;

        assert_eq!(found.total.turns, 4);
        assert_eq!(found.total.usage.input_tokens, 112);
        assert_eq!(found.total.usage.cost_usd, Some(0.75));
        assert_eq!(found.total.turns_without_cost, 2);
        assert_eq!(found.cached_share, Some(0.75));
        assert_eq!(found.worked_ms, 400);
        let results = TurnResults {
            completed: 1,
            failed: 1,
            stopped: 1,
            unknown: 1,
        };
        assert_eq!(found.results, results);
        let models = found.models.iter().map(|m| m.model.as_ref());
        let models: Vec<_> = models.flatten().map(ModelId::as_str).collect();
        assert_eq!(models, ["big", "m"]);
        let first = found.projects[0].project.as_ref().expect("is named");
        assert_eq!(
            (first.name.as_str(), first.path.as_str()),
            ("other", "/other")
        );
        assert_eq!(found.projects[1].spent.turns, 3);
    }

    #[tokio::test]
    async fn an_empty_history_has_every_period_and_nothing_else() {
        let (month, year) = read(Vec::new(), |connection| {
            Ok((
                statistics(connection, Clock::system(), StatisticsRange::Month)?,
                activity(connection, Clock::system())?,
            ))
        })
        .await;

        assert_eq!(month.periods.len(), 30);
        assert_eq!(month.total, Spent::default());
        assert_eq!(month.cached_share, None);
        assert!(month.models.is_empty() && month.projects.is_empty() && month.hours.is_empty());
        assert_eq!((year.total, year.streak, year.days.len()), (0, 0, YEAR));
    }

    #[tokio::test]
    async fn what_is_not_named_is_added_together() {
        const NAMES: [&str; 13] = [
            "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m",
        ];
        let turns = NAMES.iter().map(|&name| Past {
            project: name,
            model: name,
            ..PAST
        });

        let found = read(turns.collect(), |connection| {
            for name in NAMES {
                connection.execute(
                    "INSERT INTO extension_history
                        (project_name, project_path, provider, kind, name, count, used_at)
                     VALUES ('code', '/code', 'p', 'skill', ?1, ?2, ?3)",
                    params![name, if name == "m" { 9 } else { 1 }, NOW],
                )?;
            }
            statistics(connection, BEHIND, StatisticsRange::Week)
        })
        .await;

        let rest = |spent: Spent| (spent.turns, spent.usage.input_tokens);
        assert_eq!(found.models.len(), NAMED + 1);
        assert_eq!(found.models[NAMED].model, None);
        assert_eq!(rest(found.models[NAMED].spent), (3, 3));
        assert_eq!(found.projects.len(), NAMED + 1);
        assert_eq!(found.projects[NAMED].project, None);
        assert_eq!(rest(found.projects[NAMED].spent), (3, 3));
        assert_eq!(found.periods[6].models.len(), NAMED + 1);
        assert_eq!(found.extensions.len(), NAMED);
        let skill = ToolKind::Skill {
            name: "m".into(),
            plugin: None,
        };
        let most = ExtensionUse {
            tool: skill,
            count: 9,
        };
        assert_eq!(found.extensions[0], most);
    }

    #[tokio::test]
    async fn counts_the_streak_until_the_first_day_without_use() {
        let of = |days: &[i64]| {
            let turns = days.iter().map(|day| Past {
                ago: day * DAY,
                ..PAST
            });
            read(turns.collect(), |connection| activity(connection, BEHIND))
        };

        assert_eq!(of(&[0, 0, 1, 2, 4]).await.streak, 3);
        // Today can still have a turn.
        assert_eq!(of(&[1, 2]).await.streak, 2);
        assert_eq!(of(&[2, 3]).await.streak, 0);

        let year = of(&[0, 0, 0, 0, 1, 364, 365]).await;
        assert_eq!(year.total, 6);
        let day = |index: usize| {
            let day = &year.days[index];
            (day.date.as_str(), day.spent.turns, day.worked_ms, day.level)
        };
        assert_eq!(day(364), ("2026-12-25", 4, 400, 4));
        assert_eq!(day(363), ("2026-12-24", 1, 100, 1));
        assert_eq!(day(362), ("2026-12-23", 0, 0, 0));
        assert_eq!(day(0), ("2025-12-26", 1, 100, 1));
    }
}
