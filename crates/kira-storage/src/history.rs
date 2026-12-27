//! What the agents did, turn by turn, for the statistics.
//!
//! It outlives the sessions and projects it came from, so it repeats what it needs of them. It
//! never holds text of messages or files.

use std::time::Duration;

use kira_core::{ModelId, ProviderId, SessionId, Usage};
use rusqlite::{Row, params, types::Type};

use crate::{Error, Result, Storage, usage::count};

/// How a turn ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnResult {
    /// The agent finished it.
    Completed,
    /// It ended with an error, or the agent exited halfway.
    Failed,
    /// It was stopped before it finished.
    Stopped,
}

impl TurnResult {
    fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Completed, Self::Failed, Self::Stopped]
            .into_iter()
            .find(|result| result.as_str() == text)
    }
}

/// One turn of an agent: the session's own, a guest or a reviewer.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// Provider that ran it.
    pub provider: ProviderId,
    /// Model that ran it.
    pub model: ModelId,
    /// What it spent, as far as the provider said.
    pub usage: Usage,
    /// How long the agent worked, without the time it waited for the user. `None` for turns from
    /// before it was recorded.
    pub duration: Option<Duration>,
    /// How it ended. `None` for turns from before it was recorded.
    pub result: Option<TurnResult>,
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Turn> {
    let tokens = |column| row.get::<_, i64>(column).map(i64::unsigned_abs);
    let result: Option<String> = row.get("result")?;
    let result = result
        .map(|text| {
            TurnResult::parse(&text).ok_or_else(|| {
                let error = format!("unknown turn result `{text}`");
                rusqlite::Error::FromSqlConversionFailure(0, Type::Text, error.into())
            })
        })
        .transpose()?;
    Ok(Turn {
        provider: ProviderId::new(row.get::<_, String>("provider")?),
        model: ModelId::new(row.get::<_, String>("model")?),
        usage: Usage {
            input_tokens: tokens("input_tokens")?,
            output_tokens: tokens("output_tokens")?,
            cached_input_tokens: tokens("cached_input_tokens")?,
            cost_usd: row.get("cost_usd")?,
        },
        duration: row
            .get::<_, Option<i64>>("duration_ms")?
            .map(|millis| Duration::from_millis(millis.unsigned_abs())),
        result,
    })
}

impl Storage {
    /// Adds a turn that just ended in `session` to the history.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn record_turn(&self, session: SessionId, turn: Turn) -> Result<()> {
        self.run(move |connection| {
            let millis = turn
                .duration
                .map(|duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX));
            let saved = connection.execute(
                "INSERT INTO turn_history
                    (project_name, project_path, provider, model, input_tokens, output_tokens,
                     cached_input_tokens, cost_usd, duration_ms, result)
                 SELECT projects.name, projects.path, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
                 FROM sessions JOIN projects ON projects.id = sessions.project_id
                 WHERE sessions.id = ?1",
                params![
                    session.as_str(),
                    turn.provider.as_str(),
                    turn.model.as_str(),
                    count(turn.usage.input_tokens),
                    count(turn.usage.output_tokens),
                    count(turn.usage.cached_input_tokens),
                    turn.usage.cost_usd,
                    millis,
                    turn.result.map(TurnResult::as_str),
                ],
            )?;
            match saved {
                0 => Err(Error::NotFound),
                _ => Ok(()),
            }
        })
        .await
    }

    /// The latest turns of every project, newest first, at most `limit`.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn latest_turns(&self, limit: u32) -> Result<Vec<Turn>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached("SELECT * FROM turn_history ORDER BY id DESC LIMIT ?1")?;
            let turns = statement.query_map([limit], from_row)?;
            Ok(turns.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use kira_core::{ExtensionUse, Message, PermissionMode, Role, ToolKind};

    use super::*;
    use crate::{NewSession, ProjectId};

    async fn session(storage: &Storage) -> (ProjectId, SessionId) {
        let project = storage
            .add_project("code".into(), "/code".into())
            .await
            .expect("project")
            .id;
        let session = storage
            .create_session(NewSession {
                project_id: project.clone(),
                title: "t".into(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("fake-model"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: "/code".into(),
                branch: None,
            })
            .await
            .expect("session");
        (project, session.id)
    }

    fn turn(cost_usd: Option<f64>, result: TurnResult) -> Turn {
        Turn {
            provider: ProviderId::new("other"),
            model: ModelId::new("m"),
            usage: Usage {
                input_tokens: 10,
                output_tokens: 5,
                cached_input_tokens: 2,
                cost_usd,
            },
            duration: Some(Duration::from_millis(1_500)),
            result: Some(result),
        }
    }

    #[tokio::test]
    async fn outlives_the_session_and_the_project() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let (project, id) = session(&storage).await;
        let turns = [
            turn(None, TurnResult::Stopped),
            turn(Some(0.5), TurnResult::Failed),
            turn(Some(0.25), TurnResult::Completed),
        ];
        for turn in turns.iter().rev() {
            let saved = storage.record_turn(id.clone(), turn.clone()).await;
            saved.expect("saves");
        }
        let message = Message {
            role: Role::User,
            text: "secret".into(),
        };
        let message = storage.append_message(id.clone(), message).await;
        let skill = ToolKind::Skill {
            name: "github".into(),
            plugin: None,
        };
        let uses = vec![ExtensionUse {
            tool: skill,
            count: 3,
        }];
        storage
            .save_extensions(id.clone(), message.expect("saves").id, uses)
            .await
            .expect("saves");

        storage.delete_session(id.clone()).await.expect("deletes");
        assert_eq!(storage.latest_turns(9).await.expect("reads"), turns);
        storage.remove_project(project).await.expect("removes");

        assert_eq!(storage.latest_turns(9).await.expect("reads"), turns);
        assert_eq!(storage.latest_turns(1).await.expect("reads"), turns[..1]);
        let kept: (String, String, String, String, u32) = storage
            .run(|connection| {
                Ok(connection.query_row(
                    "SELECT turn.project_name, turn.project_path, used.provider, used.name,
                            used.count
                     FROM turn_history AS turn, extension_history AS used LIMIT 1",
                    [],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    },
                )?)
            })
            .await
            .expect("reads");
        assert_eq!(
            kept,
            (
                "code".into(),
                "/code".into(),
                "fake".into(),
                "github".into(),
                3
            )
        );
        let gone = storage.record_turn(id, turn(None, TurnResult::Completed));
        assert!(matches!(gone.await, Err(Error::NotFound)));
    }
}
