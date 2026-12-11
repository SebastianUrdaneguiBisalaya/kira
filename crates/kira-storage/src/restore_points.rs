//! Which snapshots of its files each session can go back to.

use kira_core::SessionId;
use rusqlite::{Row, params};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, Storage};

/// Restore points kept per session; older ones are dropped.
pub const MAX_RESTORE_POINTS: u32 = 50;

/// A snapshot of a session's files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RestorePoint {
    /// Increases with time.
    pub id: i64,
    /// Message it was saved before, or `None` if it was saved before a
    /// restore.
    pub message_id: Option<i64>,
    /// The snapshot in git.
    pub commit: String,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<RestorePoint> {
    Ok(RestorePoint {
        id: row.get("id")?,
        message_id: row.get("message_id")?,
        commit: row.get("commit_id")?,
        created_at: row.get("created_at")?,
    })
}

impl Storage {
    /// Records a snapshot and drops the oldest beyond [`MAX_RESTORE_POINTS`].
    /// Returns the snapshots nothing refers to anymore, to delete from git.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist.
    pub async fn add_restore_point(
        &self,
        session: SessionId,
        message_id: Option<i64>,
        commit: String,
    ) -> Result<Vec<String>> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO restore_points (session_id, message_id, commit_id)
                 VALUES (?1, ?2, ?3)",
                params![session.as_str(), message_id, commit],
            )?;
            let removed = transaction
                .prepare_cached(
                    "DELETE FROM restore_points WHERE id IN (
                        SELECT id FROM restore_points WHERE session_id = ?1
                        ORDER BY id DESC LIMIT -1 OFFSET ?2
                     )
                     RETURNING commit_id",
                )?
                .query_map(params![session.as_str(), MAX_RESTORE_POINTS], |row| {
                    row.get::<_, String>(0)
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut unused = Vec::with_capacity(removed.len());
            for commit in removed {
                // Identical files saved twice share one snapshot.
                let used: bool = transaction.query_row(
                    "SELECT EXISTS (SELECT 1 FROM restore_points
                     WHERE session_id = ?1 AND commit_id = ?2)",
                    params![session.as_str(), commit],
                    |row| row.get(0),
                )?;
                if !used {
                    unused.push(commit);
                }
            }
            transaction.commit()?;
            Ok(unused)
        })
        .await
    }

    /// A session's restore points, newest first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn restore_points(&self, session: SessionId) -> Result<Vec<RestorePoint>> {
        self.run(move |connection| {
            let mut statement = connection.prepare_cached(
                "SELECT * FROM restore_points WHERE session_id = ?1 ORDER BY id DESC LIMIT ?2",
            )?;
            let points = statement
                .query_map(params![session.as_str(), MAX_RESTORE_POINTS], from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(points)
        })
        .await
    }

    /// One restore point of a session.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if the session has no such point.
    pub async fn restore_point(&self, session: SessionId, id: i64) -> Result<RestorePoint> {
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT * FROM restore_points WHERE session_id = ?1 AND id = ?2",
                    params![session.as_str(), id],
                    from_row,
                )
                .map_err(|error| match error {
                    rusqlite::Error::QueryReturnedNoRows => Error::NotFound,
                    other => other.into(),
                })
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use kira_core::{ModelId, PermissionMode, ProviderId};

    use super::*;
    use crate::NewSession;

    #[tokio::test]
    async fn keeps_only_the_latest_points() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let project = storage
            .add_project("code".into(), "/code".into())
            .await
            .expect("project");
        let session = storage
            .create_session(NewSession {
                project_id: project.id,
                title: "t".into(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("fake-model"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: "/code".into(),
                branch: None,
            })
            .await
            .expect("session")
            .id;
        let add = |commit: String| storage.add_restore_point(session.clone(), None, commit);

        // The first two share a snapshot.
        add("shared".into()).await.expect("adds");
        add("shared".into()).await.expect("adds");
        for number in 2..MAX_RESTORE_POINTS {
            assert!(add(number.to_string()).await.expect("adds").is_empty());
        }

        // Still used by the second point, then by none.
        assert!(add("a".into()).await.expect("adds").is_empty());
        assert_eq!(add("b".into()).await.expect("adds"), ["shared"]);
        let points = storage.restore_points(session).await.expect("reads");
        assert_eq!(points.len(), MAX_RESTORE_POINTS as usize);
        assert_eq!(points[0].commit, "b");
    }
}
