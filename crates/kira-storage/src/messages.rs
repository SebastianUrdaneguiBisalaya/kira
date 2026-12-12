//! Conversation history.

use kira_core::{Message, Page, Role, SessionId, page_size};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, Storage};

/// A message as saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct StoredMessage {
    /// Increases with time, so it also pages through history.
    pub id: i64,
    /// Author and text.
    pub message: Message,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<StoredMessage> {
    let role = match row.get::<_, String>("role")?.as_str() {
        "user" => Role::User,
        _ => Role::Assistant,
    };
    Ok(StoredMessage {
        id: row.get("id")?,
        message: Message {
            role,
            text: row.get("text")?,
        },
        created_at: row.get("created_at")?,
    })
}

impl Storage {
    /// Saves a message and marks the session as recently active.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn append_message(
        &self,
        session: SessionId,
        message: Message,
    ) -> Result<StoredMessage> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let touched = transaction.execute(
                "UPDATE sessions SET updated_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)
                 WHERE id = ?1",
                [session.as_str()],
            )?;
            if touched == 0 {
                return Err(Error::NotFound);
            }
            let role = match message.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            let stored = transaction.query_row(
                "INSERT INTO messages (session_id, role, text) VALUES (?1, ?2, ?3) RETURNING *",
                params![session.as_str(), role, message.text],
                from_row,
            )?;
            transaction.commit()?;
            Ok(stored)
        })
        .await
    }

    /// Deletes messages the agent never read, with their restore points.
    /// Returns the snapshots nothing refers to anymore, to delete from git.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn delete_messages(&self, session: SessionId, ids: Vec<i64>) -> Result<Vec<String>> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let mut unused = Vec::new();
            for id in ids {
                // Identical files saved twice share one snapshot, which stays while a point of
                // another message uses it.
                let commit: Option<String> = transaction
                    .query_row(
                        "SELECT commit_id FROM restore_points AS point
                         WHERE session_id = ?1 AND message_id = ?2 AND NOT EXISTS (
                            SELECT 1 FROM restore_points AS other
                            WHERE other.session_id = ?1 AND other.commit_id = point.commit_id
                              AND other.id <> point.id
                         )",
                        params![session.as_str(), id],
                        |row| row.get(0),
                    )
                    .optional()?;
                unused.extend(commit);
                transaction.execute(
                    "DELETE FROM messages WHERE session_id = ?1 AND id = ?2",
                    params![session.as_str(), id],
                )?;
            }
            transaction.commit()?;
            Ok(unused)
        })
        .await
    }

    /// A page of history, oldest first, starting with the latest messages.
    /// Its cursor, passed as `before`, loads the older ones.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn messages(
        &self,
        session: SessionId,
        before: Option<i64>,
        limit: u32,
    ) -> Result<Page<StoredMessage, i64>> {
        self.run(move |connection| {
            let size = page_size(limit);
            let mut statement = connection.prepare_cached(
                "SELECT * FROM messages
                 WHERE session_id = ?1 AND id < ?2
                 ORDER BY id DESC
                 LIMIT ?3",
            )?;
            let newest_first = statement
                .query_map(
                    params![session.as_str(), before.unwrap_or(i64::MAX), size + 1],
                    from_row,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut page = Page::from_overfetch(newest_first, size, |oldest| oldest.id);
            page.items.reverse();
            Ok(page)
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
    async fn pages_history_backwards_in_reading_order() {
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
        for text in ["one", "two", "it's \"three\"; DROP TABLE messages"] {
            let message = Message {
                role: Role::User,
                text: text.to_owned(),
            };
            storage
                .append_message(session.clone(), message)
                .await
                .expect("saves");
        }

        let latest = storage
            .messages(session.clone(), None, 2)
            .await
            .expect("reads");
        let older = storage
            .messages(session, latest.next, 2)
            .await
            .expect("reads");

        let texts = |page: &[StoredMessage]| -> Vec<String> {
            page.iter().map(|m| m.message.text.clone()).collect()
        };
        assert_eq!(
            texts(&latest.items),
            ["two", "it's \"three\"; DROP TABLE messages"]
        );
        assert_eq!(texts(&older.items), ["one"]);
        assert_eq!(older.next, None);
    }

    #[tokio::test]
    async fn refuses_messages_for_a_missing_session() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let message = Message {
            role: Role::User,
            text: "hello".into(),
        };

        assert!(matches!(
            storage
                .append_message(SessionId::new("missing"), message)
                .await,
            Err(Error::NotFound)
        ));
    }
}
