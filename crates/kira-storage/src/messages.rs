//! Conversation history.

use kira_core::{Message, Page, ProviderId, Role, SessionId, page_size};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    Error, ProjectId, Result, Storage,
    sessions::contains_pattern,
    settings::{agents_from_text, agents_text},
};

/// Characters of a search that are used; nobody types more.
const MAX_QUERY: usize = 200;
/// Characters shown before and after what was found.
const BEFORE: usize = 40;
const AFTER: usize = 120;

/// A message as saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct StoredMessage {
    /// Increases with time, so it also pages through history.
    pub id: i64,
    /// Author and text.
    pub message: Message,
    /// The guest agent it was for or came from; `None` for the session's own.
    pub agent: Option<ProviderId>,
    /// The agents it mentions that were given no task by the end of the turn.
    pub not_started: Vec<ProviderId>,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
}

/// A session where a message contains the searched text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct MessageMatch {
    /// The latest message that contains it. Also pages through the matches.
    pub message_id: i64,
    /// The session.
    pub session_id: SessionId,
    /// Its title.
    pub title: String,
    /// The project it belongs to.
    pub project_id: ProjectId,
    /// The part of the message around the text.
    pub fragment: Fragment,
}

/// Part of a message, on one line, split around what was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Fragment {
    /// What comes before.
    pub before: String,
    /// The text as the message has it.
    pub found: String,
    /// What comes after.
    pub after: String,
}

impl Fragment {
    /// Finds `query` as `LIKE` does: ignoring the case of ASCII letters only.
    fn around(text: &str, query: &str) -> Self {
        let start = text
            .as_bytes()
            .windows(query.len().max(1))
            .position(|part| part.eq_ignore_ascii_case(query.as_bytes()))
            .unwrap_or(0);
        let end = (start + query.len()).min(text.len());
        let (before, rest) = text.split_at(start);
        let (found, after) = rest.split_at(end - start);
        let from = before
            .char_indices()
            .rev()
            .nth(BEFORE)
            .map(|(at, c)| at + c.len_utf8());
        let to = after.char_indices().nth(AFTER).map(|(at, _)| at);
        Self {
            before: match from {
                Some(from) => format!("…{}", one_line(&before[from..])),
                None => one_line(before).trim_start().to_owned(),
            },
            found: one_line(found),
            after: match to {
                Some(to) => format!("{}…", one_line(&after[..to])),
                None => one_line(after).trim_end().to_owned(),
            },
        }
    }
}

/// Turns every run of spaces and line breaks into one space.
fn one_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    for c in text.chars() {
        if !c.is_whitespace() {
            line.push(c);
        } else if !line.ends_with(' ') {
            line.push(' ');
        }
    }
    line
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
        agent: row.get::<_, Option<String>>("agent")?.map(ProviderId::new),
        not_started: agents_from_text(row.get_ref("not_started")?.as_str()?),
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

    /// Records the agents a message mentions that were given no task.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such message.
    pub async fn set_not_started(&self, message: i64, agents: Vec<ProviderId>) -> Result<()> {
        self.run(move |connection| {
            let changed = connection.execute(
                "UPDATE messages SET not_started = ?2 WHERE id = ?1",
                params![message, agents_text(&agents)],
            )?;
            (changed > 0).then_some(()).ok_or(Error::NotFound)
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

    /// Sessions where a message contains `query`, most recent message first.
    /// Each session appears once, with its latest match. `after` is the cursor
    /// of the previous page. An empty query finds nothing.
    ///
    /// Reads every message: histories are small enough for `LIKE`, and an index
    /// would cost disk and time on every write.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn search_messages(
        &self,
        query: String,
        after: Option<i64>,
        limit: u32,
    ) -> Result<Page<MessageMatch, i64>> {
        let query: String = query.chars().take(MAX_QUERY).collect();
        if query.is_empty() {
            return Ok(Page {
                items: Vec::new(),
                next: None,
            });
        }
        self.run(move |connection| {
            let size = page_size(limit);
            let mut statement = connection.prepare_cached(
                "SELECT messages.id, messages.session_id, messages.text,
                        sessions.title, sessions.project_id
                 FROM (
                    SELECT MAX(id) AS id FROM messages
                    WHERE text LIKE ?1 ESCAPE '\\'
                    GROUP BY session_id
                 ) AS latest
                 JOIN messages ON messages.id = latest.id
                 JOIN sessions ON sessions.id = messages.session_id
                 WHERE latest.id < ?2
                 ORDER BY latest.id DESC
                 LIMIT ?3",
            )?;
            let matches = statement
                .query_map(
                    params![
                        contains_pattern(&query),
                        after.unwrap_or(i64::MAX),
                        size + 1
                    ],
                    |row| {
                        Ok(MessageMatch {
                            message_id: row.get(0)?,
                            session_id: SessionId::new(row.get::<_, String>(1)?),
                            fragment: Fragment::around(row.get_ref(2)?.as_str()?, &query),
                            title: row.get(3)?,
                            project_id: ProjectId(row.get(4)?),
                        })
                    },
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Page::from_overfetch(matches, size, |last| last.message_id))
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

        // As older versions saved the answer of a guest.
        let guest = ProviderId::new("guest");
        let id = session.as_str().to_owned();
        storage
            .run(move |connection| {
                connection.execute(
                    "INSERT INTO messages (session_id, role, text, agent)
                     VALUES (?1, 'assistant', 'from a guest', 'guest')",
                    [id],
                )?;
                Ok(())
            })
            .await
            .expect("saves");
        let missing = vec![ProviderId::new("a"), ProviderId::new("b")];
        let third = storage.messages(session.clone(), None, 2).await;
        let third = third.expect("reads").items[0].id;
        storage
            .set_not_started(third, missing.clone())
            .await
            .expect("saves");
        let last = storage
            .messages(session.clone(), None, 2)
            .await
            .expect("reads")
            .items;
        assert_eq!(last[0].agent, None);
        assert_eq!(last[0].not_started, missing);
        assert_eq!(last[1].agent, Some(guest));
        assert!(last[1].not_started.is_empty());
        storage
            .delete_messages(session.clone(), vec![last[1].id])
            .await
            .expect("deletes");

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
    async fn finds_sessions_by_what_was_said() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let project = storage
            .add_project("code".into(), "/code".into())
            .await
            .expect("project");
        let mut ids = Vec::new();
        for (title, texts) in [
            ("first", vec!["the Login fails", "login fixed", "done"]),
            ("second", vec!["100% of a_b", "nothing here"]),
            ("third", vec!["LOGIN again"]),
        ] {
            let session = storage
                .create_session(NewSession {
                    project_id: project.id.clone(),
                    title: title.into(),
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
            for text in texts {
                let message = Message {
                    role: Role::Assistant,
                    text: text.to_owned(),
                };
                let stored = storage
                    .append_message(session.clone(), message)
                    .await
                    .expect("saves");
                ids.push(stored.id);
            }
        }
        let search = |query: &str, after| storage.search_messages(query.to_owned(), after, 1);

        let newest = search("login", None).await.expect("searches");
        let older = search("login", newest.next).await.expect("searches");
        assert_eq!(newest.items[0].title, "third");
        assert_eq!(newest.items[0].fragment.found, "LOGIN");
        // Once per session, with its latest match.
        assert_eq!(older.items[0].title, "first");
        assert_eq!(older.items[0].message_id, ids[1]);
        assert_eq!(older.next, None);

        // Wildcards are text like any other.
        for (query, found) in [("%", 1), ("a_b", 1), ("a%b", 0), ("_", 1), ("", 0)] {
            let page = search(query, None).await.expect("searches");
            assert_eq!((page.items.len(), page.next), (found, None), "{query}");
        }
    }

    #[test]
    fn shows_the_text_around_what_was_found() {
        let short = Fragment::around("  Año\n\n  nuevo: login ok \n", "LOGIN");
        assert_eq!(
            (&*short.before, &*short.found, &*short.after),
            ("Año nuevo: ", "login", " ok")
        );

        let text = format!("{}x{}", "ñ".repeat(100), "é".repeat(200));
        let long = Fragment::around(&text, "x");
        assert_eq!(long.before, format!("…{}", "ñ".repeat(BEFORE)));
        assert_eq!(long.found, "x");
        assert_eq!(long.after, format!("{}…", "é".repeat(AFTER)));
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
