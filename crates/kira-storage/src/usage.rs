//! Tokens and cost spent by each session.

use kira_core::{SessionId, Usage};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, Storage};

/// SQLite integers are signed; no real count gets near the limit.
pub(crate) fn count(tokens: u64) -> i64 {
    i64::try_from(tokens).unwrap_or(i64::MAX)
}

/// How full the model's context was after a session's latest turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ContextUse {
    /// Tokens the last turn read, which is what the conversation weighs.
    pub tokens: u64,
    /// Size of the window, if the provider reported it.
    pub window: Option<u64>,
}

impl Storage {
    /// Saves what one turn spent, along with the model that ran it and the
    /// size of its context window, when known.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn record_usage(
        &self,
        session: SessionId,
        usage: Usage,
        context_window: Option<u64>,
        context_tokens: Option<u64>,
    ) -> Result<()> {
        self.run(move |connection| {
            let saved = connection.execute(
                "INSERT INTO usage
                    (session_id, model, input_tokens, output_tokens, cached_input_tokens,
                     cost_usd, context_window, context_tokens)
                 SELECT id, model, ?2, ?3, ?4, ?5, ?6, ?7 FROM sessions WHERE id = ?1",
                params![
                    session.as_str(),
                    count(usage.input_tokens),
                    count(usage.output_tokens),
                    count(usage.cached_input_tokens),
                    usage.cost_usd,
                    context_window.map(count),
                    context_tokens.map(count),
                ],
            )?;
            match saved {
                0 => Err(Error::NotFound),
                _ => Ok(()),
            }
        })
        .await
    }

    /// Everything a session has spent. The cost is `None` if no turn reported
    /// one; a session without turns has spent nothing.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn session_usage(&self, session: SessionId) -> Result<Usage> {
        self.run(move |connection| {
            let mut statement = connection.prepare_cached(
                "SELECT COALESCE(SUM(input_tokens), 0),
                        COALESCE(SUM(output_tokens), 0),
                        COALESCE(SUM(cached_input_tokens), 0),
                        SUM(cost_usd)
                 FROM usage WHERE session_id = ?1",
            )?;
            Ok(statement.query_row([session.as_str()], |row| {
                let tokens = |column| row.get::<_, i64>(column).map(i64::unsigned_abs);
                Ok(Usage {
                    input_tokens: tokens(0)?,
                    output_tokens: tokens(1)?,
                    cached_input_tokens: tokens(2)?,
                    cost_usd: row.get(3)?,
                })
            })?)
        })
        .await
    }
}

impl Storage {
    /// How full the context was after the latest turn of a session; empty
    /// for a session without turns, or whose last turn predates the record.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn session_context(&self, session: SessionId) -> Result<ContextUse> {
        self.run(move |connection| {
            let latest = connection
                .query_row(
                    "SELECT COALESCE(context_tokens, 0), context_window
                     FROM usage WHERE session_id = ?1 ORDER BY id DESC LIMIT 1",
                    [session.as_str()],
                    |row| {
                        Ok(ContextUse {
                            tokens: row.get::<_, i64>(0)?.unsigned_abs(),
                            window: row.get::<_, Option<i64>>(1)?.map(i64::unsigned_abs),
                        })
                    },
                )
                .optional()?;
            Ok(latest.unwrap_or_default())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use kira_core::{ModelId, PermissionMode, ProviderId};

    use super::*;
    use crate::NewSession;

    async fn session(storage: &Storage, path: &str) -> SessionId {
        let project = storage
            .add_project(path.into(), path.into())
            .await
            .expect("project");
        storage
            .create_session(NewSession {
                project_id: project.id,
                title: "t".into(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("fake-model"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: path.into(),
                branch: None,
            })
            .await
            .expect("session")
            .id
    }

    fn turn(tokens: u64, cost_usd: Option<f64>) -> Usage {
        Usage {
            input_tokens: tokens,
            output_tokens: tokens * 2,
            cached_input_tokens: tokens * 3,
            cost_usd,
        }
    }

    #[tokio::test]
    async fn adds_up_the_turns_of_one_session_only() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let one = session(&storage, "/one").await;
        let two = session(&storage, "/two").await;
        for usage in [turn(10, Some(0.5)), turn(1, None), turn(5, Some(0.25))] {
            storage
                .record_usage(one.clone(), usage, None, None)
                .await
                .expect("saves");
        }
        storage
            .record_usage(two.clone(), turn(100, None), None, None)
            .await
            .expect("saves");

        let first = storage.session_usage(one).await.expect("reads");
        let second = storage.session_usage(two).await.expect("reads");

        assert_eq!(
            first,
            Usage {
                input_tokens: 16,
                output_tokens: 32,
                cached_input_tokens: 48,
                cost_usd: Some(0.75),
            }
        );
        // Unknown cost stays unknown, which is not the same as free.
        assert_eq!(second, turn(100, None));
    }

    #[tokio::test]
    async fn belongs_to_an_existing_session() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let id = session(&storage, "/code").await;
        storage
            .record_usage(id.clone(), turn(1, None), None, None)
            .await
            .expect("saves");

        storage.delete_session(id.clone()).await.expect("deletes");

        assert_eq!(
            storage.session_usage(id.clone()).await.expect("reads"),
            Usage::default()
        );
        assert!(matches!(
            storage.record_usage(id, turn(1, None), None, None).await,
            Err(Error::NotFound)
        ));
    }

    #[tokio::test]
    async fn remembers_how_full_the_context_was_after_the_last_turn() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let id = session(&storage, "/ctx").await;
        assert_eq!(
            storage.session_context(id.clone()).await.expect("reads"),
            ContextUse::default()
        );

        storage
            .record_usage(id.clone(), turn(10, None), Some(200_000), Some(7))
            .await
            .expect("saves");
        storage
            .record_usage(id.clone(), turn(20, None), None, None)
            .await
            .expect("saves");

        // The latest turn counts. One from before the context was kept is unknown, not its
        // input: that adds up every request of the turn and would show a full window.
        assert_eq!(
            storage.session_context(id.clone()).await.expect("reads"),
            ContextUse {
                tokens: 0,
                window: None
            }
        );

        // A turn that knows its context uses it, not the sum of its requests.
        storage
            .record_usage(id.clone(), turn(500, None), Some(1_000), Some(42))
            .await
            .expect("saves");
        assert_eq!(
            storage.session_context(id).await.expect("reads"),
            ContextUse {
                tokens: 42,
                window: Some(1_000)
            }
        );
    }
}
