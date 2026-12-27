//! Tasks that the agent of a session gave to other agents.

use std::path::PathBuf;

use kira_core::{Effort, ModelId, ProviderId, SessionId};
use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use serde::{Deserialize, Serialize};

use crate::{
    Error, Result, Storage,
    sessions::{effort_from_text, effort_text},
};

/// Most tasks given for one page of the chat; the latest ones stay.
const MAX_SUMMARIES: u32 = 200;

/// How far a task got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum TaskState {
    /// Its agent works on it.
    Working,
    /// Its agent finished it.
    Done,
    /// Its agent could not finish it.
    Failed,
    /// It was stopped by the user or by the agent that gave it.
    Cancelled,
    /// Kira quit, or the agent that gave it ended, before it was finished.
    Interrupted,
}

impl TaskState {
    /// Its name, as stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [
            Self::Working,
            Self::Done,
            Self::Failed,
            Self::Cancelled,
            Self::Interrupted,
        ]
        .into_iter()
        .find(|state| state.as_str() == text)
    }
}

/// A task about to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTask {
    /// What it is, in a few words.
    pub title: String,
    /// Everything its agent is told.
    pub prompt: String,
    /// The agent that does it.
    pub agent: ProviderId,
    /// Its model.
    pub model: ModelId,
    /// Its effort, or `None` for the provider's default.
    pub effort: Option<Effort>,
    /// It may change files, and not only read them.
    pub changes_files: bool,
}

/// A stored task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRecord {
    /// Increases with time and is never used again.
    pub id: i64,
    /// What was asked.
    pub task: NewTask,
    /// How far it got.
    pub state: TaskState,
    /// What its agent wrote, once it ended.
    pub result: Option<String>,
    /// Why it failed.
    pub error: Option<String>,
    /// Its git worktree, while there is one.
    pub worktree: Option<PathBuf>,
    /// The branch with its work, if it has one.
    pub branch: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    /// When it ended, in milliseconds since the Unix epoch.
    pub ended_at: Option<i64>,
}

/// What the chat shows of a task. What its agent wrote is read apart, since it can be long.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct TaskSummary {
    /// Which one.
    pub id: i64,
    /// The latest message of the session when it started, so the chat shows it after that one. 0
    /// if there was none.
    pub message_id: i64,
    /// What it is, in a few words.
    pub title: String,
    /// The agent that does it.
    pub agent: ProviderId,
    /// How far it got.
    pub state: TaskState,
    /// Why it failed.
    pub error: Option<String>,
    /// The branch with its work, if it has one.
    pub branch: Option<String>,
}

/// A task that an agent is doing now, as the list of sessions shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkingTask {
    /// Which one.
    pub id: i64,
    /// The session whose agent gave it.
    pub session_id: SessionId,
    /// What it is, in a few words.
    pub title: String,
    /// The agent that does it.
    pub agent: ProviderId,
}

fn state_from_row(row: &Row<'_>) -> rusqlite::Result<TaskState> {
    let state: String = row.get("state")?;
    TaskState::parse(&state).ok_or_else(|| {
        let error = format!("unknown task state `{state}`");
        rusqlite::Error::FromSqlConversionFailure(0, Type::Text, error.into())
    })
}

fn summary_from_row(row: &Row<'_>) -> rusqlite::Result<TaskSummary> {
    Ok(TaskSummary {
        id: row.get("id")?,
        message_id: row.get("message_id")?,
        title: row.get("title")?,
        agent: ProviderId::new(row.get::<_, String>("provider")?),
        state: state_from_row(row)?,
        error: row.get("error")?,
        branch: row.get("branch")?,
    })
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<TaskRecord> {
    let effort: Option<String> = row.get("effort")?;
    Ok(TaskRecord {
        id: row.get("id")?,
        task: NewTask {
            title: row.get("title")?,
            prompt: row.get("prompt")?,
            agent: ProviderId::new(row.get::<_, String>("provider")?),
            model: ModelId::new(row.get::<_, String>("model")?),
            effort: effort.map(|text| effort_from_text(&text)).transpose()?,
            changes_files: row.get("changes_files")?,
        },
        state: state_from_row(row)?,
        result: row.get("result")?,
        error: row.get("error")?,
        worktree: row.get::<_, Option<String>>("worktree")?.map(PathBuf::from),
        branch: row.get("branch")?,
        created_at: row.get("created_at")?,
        ended_at: row.get("ended_at")?,
    })
}

/// Marks the tasks that were working when Kira ended, since nobody works on them anymore.
pub(crate) fn settle_interrupted(connection: &Connection) -> Result<()> {
    connection.execute(
        "UPDATE tasks SET state = 'interrupted', ended_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)
         WHERE state = 'working'",
        [],
    )?;
    Ok(())
}

impl Storage {
    /// Adds a task that starts to work, after the latest message of the session.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist.
    pub async fn add_task(&self, session: SessionId, task: NewTask) -> Result<TaskSummary> {
        self.run(move |connection| {
            let added = connection.query_row(
                "INSERT INTO tasks
                    (session_id, title, prompt, provider, model, effort, changes_files, state,
                     message_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'working',
                     ifnull((SELECT MAX(id) FROM messages WHERE session_id = ?1), 0))
                 RETURNING *",
                params![
                    session.as_str(),
                    task.title,
                    task.prompt,
                    task.agent.as_str(),
                    task.model.as_str(),
                    task.effort.map(effort_text),
                    task.changes_files,
                ],
                summary_from_row,
            )?;
            Ok(added)
        })
        .await
    }

    /// Records where the work of a task is.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such task, [`Error::InvalidPath`] if the path is not
    /// valid UTF-8.
    pub async fn set_task_folder(
        &self,
        id: i64,
        worktree: Option<PathBuf>,
        branch: Option<String>,
    ) -> Result<()> {
        let worktree = worktree
            .map(|path| {
                let text = path.into_os_string().into_string();
                text.map_err(|path| Error::InvalidPath(path.into()))
            })
            .transpose()?;
        self.run(move |connection| {
            let changed = connection.execute(
                "UPDATE tasks SET worktree = ?2, branch = ?3 WHERE id = ?1",
                params![id, worktree, branch],
            )?;
            (changed > 0).then_some(()).ok_or(Error::NotFound)
        })
        .await
    }

    /// Records how a task ended.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such task.
    pub async fn finish_task(
        &self,
        id: i64,
        state: TaskState,
        result: Option<String>,
        error: Option<String>,
    ) -> Result<()> {
        self.run(move |connection| {
            let changed = connection.execute(
                "UPDATE tasks SET state = ?2, result = ?3, error = ?4,
                    ended_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)
                 WHERE id = ?1",
                params![id, state.as_str(), result, error],
            )?;
            (changed > 0).then_some(()).ok_or(Error::NotFound)
        })
        .await
    }

    /// One task of a session.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if the session has no such task.
    pub async fn task(&self, session: SessionId, id: i64) -> Result<TaskRecord> {
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT * FROM tasks WHERE session_id = ?1 AND id = ?2",
                    params![session.as_str(), id],
                    from_row,
                )
                .optional()?
                .ok_or(Error::NotFound)
        })
        .await
    }

    /// The tasks of a session that go in a page of its chat, in order: those that started after
    /// message `from` and before message `before`, or until now.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn task_summaries(
        &self,
        session: SessionId,
        from: i64,
        before: Option<i64>,
    ) -> Result<Vec<TaskSummary>> {
        self.run(move |connection| {
            let mut statement = connection.prepare_cached(
                "SELECT id, message_id, title, provider, state, error, branch FROM tasks
                 WHERE session_id = ?1 AND message_id >= ?2 AND message_id < ?3
                 ORDER BY message_id DESC, id DESC
                 LIMIT ?4",
            )?;
            let mut tasks = statement
                .query_map(
                    params![
                        session.as_str(),
                        from,
                        before.unwrap_or(i64::MAX),
                        MAX_SUMMARIES
                    ],
                    summary_from_row,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            tasks.reverse();
            Ok(tasks)
        })
        .await
    }

    /// The tasks being done now in every session, oldest first. Few: a session has a limit of
    /// them.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn working_tasks(&self) -> Result<Vec<WorkingTask>> {
        self.run(|connection| {
            // A session with a working task is not done, so only the tasks of the active ones are
            // looked at. `CROSS JOIN` keeps that order.
            let mut statement = connection.prepare_cached(
                "SELECT tasks.id, tasks.session_id, tasks.title, tasks.provider
                 FROM sessions CROSS JOIN tasks ON tasks.session_id = sessions.id
                 WHERE sessions.state <> 'done' AND tasks.state = 'working'
                 ORDER BY tasks.id",
            )?;
            let tasks = statement
                .query_map([], |row| {
                    Ok(WorkingTask {
                        id: row.get(0)?,
                        session_id: SessionId::new(row.get::<_, String>(1)?),
                        title: row.get(2)?,
                        agent: ProviderId::new(row.get::<_, String>(3)?),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(tasks)
        })
        .await
    }

    /// The worktrees that hold the work of a session's tasks.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn task_worktrees(&self, session: SessionId) -> Result<Vec<PathBuf>> {
        self.run(move |connection| {
            let mut statement = connection.prepare_cached(
                "SELECT worktree FROM tasks WHERE session_id = ?1 AND worktree IS NOT NULL",
            )?;
            let paths = statement
                .query_map([session.as_str()], |row| {
                    row.get::<_, String>(0).map(PathBuf::from)
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(paths)
        })
        .await
    }

    /// The worktrees that hold the work of any task.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn all_task_worktrees(&self) -> Result<Vec<PathBuf>> {
        self.run(|connection| {
            let mut statement = connection
                .prepare_cached("SELECT worktree FROM tasks WHERE worktree IS NOT NULL")?;
            let paths = statement
                .query_map([], |row| row.get::<_, String>(0).map(PathBuf::from))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(paths)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use kira_core::{Message, PermissionMode, Role, SessionState};

    use super::*;
    use crate::NewSession;

    async fn session(storage: &Storage) -> SessionId {
        let project = storage
            .add_project("code".into(), "/code".into())
            .await
            .expect("project");
        storage
            .create_session(NewSession {
                project_id: project.id,
                title: "t".into(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("m"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: "/code".into(),
                branch: None,
            })
            .await
            .expect("session")
            .id
    }

    fn task() -> NewTask {
        NewTask {
            title: "Look".into(),
            prompt: "Look at this".into(),
            agent: ProviderId::new("other"),
            model: ModelId::new("m"),
            effort: Some(Effort::High),
            changes_files: true,
        }
    }

    #[tokio::test]
    async fn lists_the_tasks_being_done() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let session = session(&storage).await;
        let add = async || {
            let added = storage.add_task(session.clone(), task()).await;
            added.expect("adds").id
        };
        let (working, ended) = (add().await, add().await);
        storage
            .set_session_state(session.clone(), SessionState::Working)
            .await
            .expect("sets");
        storage
            .finish_task(ended, TaskState::Done, None, None)
            .await
            .expect("ends");

        let expected = WorkingTask {
            id: working,
            session_id: session.clone(),
            title: "Look".into(),
            agent: ProviderId::new("other"),
        };
        assert_eq!(storage.working_tasks().await.expect("reads"), [expected]);
    }

    #[tokio::test]
    async fn keeps_a_task_with_its_session() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let session = session(&storage).await;
        let id = storage
            .add_task(session.clone(), task())
            .await
            .expect("adds")
            .id;
        let tree = PathBuf::from("/trees/1");
        storage
            .set_task_folder(id, Some(tree.clone()), Some("task".into()))
            .await
            .expect("saves");
        assert_eq!(storage.all_task_worktrees().await.expect("reads"), [tree]);
        storage
            .finish_task(id, TaskState::Done, Some("ok".into()), None)
            .await
            .expect("ends");

        let stored = storage.task(session.clone(), id).await.expect("reads");
        assert_eq!(stored.task, task());
        assert_eq!(stored.state, TaskState::Done);
        assert_eq!(stored.result.as_deref(), Some("ok"));
        assert_eq!(stored.branch.as_deref(), Some("task"));
        assert!(stored.ended_at.is_some());
        let other = storage.task(SessionId::new("other"), id).await;
        assert!(matches!(other, Err(Error::NotFound)));

        storage.delete_session(session).await.expect("deletes");
        assert!(
            storage
                .all_task_worktrees()
                .await
                .expect("reads")
                .is_empty()
        );
    }

    #[tokio::test]
    async fn a_page_of_the_chat_has_the_tasks_that_started_in_it() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let session = session(&storage).await;
        let mut started = Vec::new();
        // One before any message, and two after each of the others.
        started.push(storage.add_task(session.clone(), task()).await);
        for text in ["one", "two"] {
            let message = Message {
                role: Role::User,
                text: text.into(),
            };
            let stored = storage.append_message(session.clone(), message).await;
            let stored = stored.expect("saves").id;
            for _ in 0..2 {
                let added = storage.add_task(session.clone(), task()).await;
                assert_eq!(added.as_ref().expect("adds").message_id, stored);
                started.push(added);
            }
        }
        let started: Vec<_> = started
            .into_iter()
            .map(|task| task.expect("adds"))
            .collect();
        let latest = started[4].message_id;

        let page = async |from, before| {
            let read = storage.task_summaries(session.clone(), from, before);
            read.await.expect("reads")
        };
        assert_eq!(page(latest, None).await, started[3..]);
        assert_eq!(page(0, Some(latest)).await, started[..3]);
        let other = storage.task_summaries(SessionId::new("other"), 0, None);
        assert!(other.await.expect("reads").is_empty());
    }

    #[tokio::test]
    async fn a_task_cut_short_is_interrupted() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let session = session(&storage).await;
        let cut = storage
            .add_task(session.clone(), task())
            .await
            .expect("adds")
            .id;
        let done = storage
            .add_task(session.clone(), task())
            .await
            .expect("adds")
            .id;
        storage
            .finish_task(done, TaskState::Done, None, None)
            .await
            .expect("ends");

        // What opening the database does.
        storage
            .run(|connection| settle_interrupted(connection))
            .await
            .expect("settles");

        let state = async |id| {
            storage
                .task(session.clone(), id)
                .await
                .expect("reads")
                .state
        };
        assert_eq!(state(cut).await, TaskState::Interrupted);
        assert_eq!(state(done).await, TaskState::Done);
    }
}
