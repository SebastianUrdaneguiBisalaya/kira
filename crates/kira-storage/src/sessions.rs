//! Sessions: their settings, state, and how to find them again.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use kira_core::{
    Effort, ModelId, Page, PermissionMode, ProviderId, ResumeToken, SessionId, SessionState,
    page_size,
};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params, types::Type};
use serde::{Deserialize, Serialize};

use crate::{
    Error, ProjectId, Result, Storage,
    projects::path_text,
    reclaim,
    settings::{AgentModel, model_from_row},
};

/// What is needed to create a session.
#[derive(Clone, Debug)]
pub struct NewSession {
    /// Project it belongs to.
    pub project_id: ProjectId,
    /// Title shown in the list.
    pub title: String,
    /// Provider that runs it.
    pub provider: ProviderId,
    /// Model in use.
    pub model: ModelId,
    /// How much the agent may do without asking.
    pub permission_mode: PermissionMode,
    /// How much it thinks; `None` leaves the provider's default.
    pub effort: Option<Effort>,
    /// Project folder or worktree the agent works in.
    pub working_dir: PathBuf,
    /// Branch checked out in the folder, if it is a git repository.
    pub branch: Option<String>,
}

/// A stored session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    /// Identifier.
    pub id: SessionId,
    /// Project it belongs to.
    pub project_id: ProjectId,
    /// Title shown in the list.
    pub title: String,
    /// Provider that runs it.
    pub provider: ProviderId,
    /// Model in use.
    pub model: ModelId,
    /// How much the agent may do without asking.
    pub permission_mode: PermissionMode,
    /// How much it thinks; `None` leaves the provider's default.
    pub effort: Option<Effort>,
    /// Where it is in its lifecycle.
    pub state: SessionState,
    /// Project folder or worktree the agent works in.
    pub working_dir: PathBuf,
    /// Branch last seen checked out in its folder; `None` without git or with a detached `HEAD`.
    pub branch: Option<String>,
    /// Value to continue the conversation with the provider.
    pub resume_token: Option<ResumeToken>,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    /// Last activity, in milliseconds since the Unix epoch.
    pub updated_at: i64,
}

/// Position after the last session of a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionCursor {
    /// `updated_at` of that session.
    pub updated_at: i64,
    /// Its id, to order sessions updated in the same millisecond.
    pub id: SessionId,
}

impl From<&SessionRecord> for SessionCursor {
    fn from(session: &SessionRecord) -> Self {
        Self {
            updated_at: session.updated_at,
            id: session.id.clone(),
        }
    }
}

/// Which sessions to list. The default is the most recent ones.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SessionFilter {
    /// Only this project.
    pub project_id: Option<ProjectId>,
    /// Only titles containing this text.
    pub query: Option<String>,
    /// Only sessions in one of these states. Empty means any state.
    pub states: Vec<SessionState>,
    /// Only sessions after this position.
    pub after: Option<SessionCursor>,
    /// Page size, at most [`MAX_PAGE`](kira_core::MAX_PAGE). Zero means the maximum.
    pub limit: u32,
}

/// How many sessions there are in each state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionCounts {
    /// Those that need the user.
    pub waiting: u32,
    /// Those whose agent is working.
    pub working: u32,
    /// Those whose last turn finished.
    pub done: u32,
}

pub(crate) fn mode_text(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Ask => "ask",
        PermissionMode::AcceptEdits => "accept_edits",
        PermissionMode::Plan => "plan",
    }
}

pub(crate) fn mode_from_text(text: &str) -> rusqlite::Result<PermissionMode> {
    match text {
        "ask" => Ok(PermissionMode::Ask),
        "accept_edits" => Ok(PermissionMode::AcceptEdits),
        "plan" => Ok(PermissionMode::Plan),
        other => Err(unknown_value("permission mode", other)),
    }
}

pub(crate) fn effort_text(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
        Effort::XHigh => "xhigh",
        Effort::Max => "max",
    }
}

pub(crate) fn effort_from_text(text: &str) -> rusqlite::Result<Effort> {
    match text {
        "low" => Ok(Effort::Low),
        "medium" => Ok(Effort::Medium),
        "high" => Ok(Effort::High),
        "xhigh" => Ok(Effort::XHigh),
        "max" => Ok(Effort::Max),
        other => Err(unknown_value("effort", other)),
    }
}

fn state_text(state: SessionState) -> &'static str {
    match state {
        SessionState::Working => "working",
        SessionState::Waiting => "waiting",
        SessionState::Done => "done",
    }
}

pub(crate) fn unknown_value(column: &str, value: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        Type::Text,
        format!("unknown {column} `{value}`").into(),
    )
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<SessionRecord> {
    let mode: String = row.get("permission_mode")?;
    let state: String = row.get("state")?;
    Ok(SessionRecord {
        id: SessionId::new(row.get::<_, String>("id")?),
        project_id: ProjectId(row.get("project_id")?),
        title: row.get("title")?,
        provider: ProviderId::new(row.get::<_, String>("provider")?),
        model: ModelId::new(row.get::<_, String>("model")?),
        permission_mode: mode_from_text(&mode)?,
        effort: row
            .get::<_, Option<String>>("effort")?
            .map(|text| effort_from_text(&text))
            .transpose()?,
        state: match state.as_str() {
            "working" => SessionState::Working,
            "waiting" => SessionState::Waiting,
            "done" => SessionState::Done,
            other => return Err(unknown_value("state", other)),
        },
        working_dir: row.get::<_, String>("working_dir")?.into(),
        branch: row.get("branch")?,
        resume_token: row
            .get::<_, Option<String>>("resume_token")?
            .map(ResumeToken::new),
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

/// No agent survives the app, so a session still marked as active at startup was
/// interrupted by a quit or a crash.
pub(crate) fn settle_interrupted(connection: &Connection) -> Result<()> {
    connection.execute(
        "UPDATE sessions SET state = 'done' WHERE state <> 'done'",
        [],
    )?;
    Ok(())
}

/// Matches `text` literally inside a `LIKE` pattern.
pub(crate) fn contains_pattern(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

impl Storage {
    /// Creates a session. It starts as done, since no turn is running yet.
    ///
    /// # Errors
    ///
    /// Fails if the project does not exist or the path is not UTF-8.
    pub async fn create_session(&self, new: NewSession) -> Result<SessionRecord> {
        let working_dir = path_text(&new.working_dir)?;
        self.run(move |connection| {
            Ok(connection.query_row(
                "INSERT INTO sessions
                    (project_id, title, provider, model, permission_mode, effort, state, working_dir, branch)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'done', ?7, ?8)
                 RETURNING *",
                params![
                    new.project_id.0,
                    new.title,
                    new.provider.as_str(),
                    new.model.as_str(),
                    mode_text(new.permission_mode),
                    new.effort.map(effort_text),
                    working_dir,
                    new.branch,
                ],
                from_row,
            )?)
        })
        .await
    }

    /// One session.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn session(&self, id: SessionId) -> Result<SessionRecord> {
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT * FROM sessions WHERE id = ?1",
                    [id.as_str()],
                    from_row,
                )
                .map_err(|error| match error {
                    rusqlite::Error::QueryReturnedNoRows => Error::NotFound,
                    other => other.into(),
                })
        })
        .await
    }

    /// Sessions matching `filter`, most recently active first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn sessions(
        &self,
        filter: SessionFilter,
    ) -> Result<Page<SessionRecord, SessionCursor>> {
        self.run(move |connection| {
            let project = filter.project_id.map(|id| id.0);
            let pattern = filter
                .query
                .filter(|query| !query.is_empty())
                .map(|query| contains_pattern(&query));
            // The three states are fixed placeholders, so a short list repeats its first one.
            let mut states = filter.states.iter().copied().map(state_text);
            let first = states.next();
            let second = states.next().or(first);
            let third = states.next().or(first);
            let after_time = filter.after.as_ref().map(|cursor| cursor.updated_at);
            let after_id = filter.after.as_ref().map(|cursor| cursor.id.as_str());
            let size = page_size(filter.limit);
            let mut statement = connection.prepare_cached(
                "SELECT * FROM sessions
                 WHERE (?1 IS NULL OR project_id = ?1)
                   AND (?2 IS NULL OR title LIKE ?2 ESCAPE '\\')
                   AND (?3 IS NULL OR (updated_at, id) < (?3, ?4))
                   AND (?6 IS NULL OR state IN (?6, ?7, ?8))
                 ORDER BY updated_at DESC, id DESC
                 LIMIT ?5",
            )?;
            let sessions = statement
                .query_map(
                    params![
                        project,
                        pattern,
                        after_time,
                        after_id,
                        size + 1,
                        first,
                        second,
                        third
                    ],
                    from_row,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Page::from_overfetch(sessions, size, |last| last.into()))
        })
        .await
    }

    /// How many sessions of `project`, or of all of them, there are in each state.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn session_counts(&self, project: Option<ProjectId>) -> Result<SessionCounts> {
        self.run(move |connection| {
            let mut statement = connection.prepare_cached(
                "SELECT COUNT(*) FILTER (WHERE state = 'waiting'),
                        COUNT(*) FILTER (WHERE state = 'working'),
                        COUNT(*) FILTER (WHERE state = 'done')
                 FROM sessions
                 WHERE (?1 IS NULL OR project_id = ?1)",
            )?;
            let counts = statement.query_row([project.map(|id| id.0)], |row| {
                Ok(SessionCounts {
                    waiting: row.get(0)?,
                    working: row.get(1)?,
                    done: row.get(2)?,
                })
            })?;
            Ok(counts)
        })
        .await
    }

    /// Changes the title.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn rename_session(&self, id: SessionId, title: String) -> Result<()> {
        self.update(id, "UPDATE sessions SET title = ?2 WHERE id = ?1", title)
            .await
    }

    /// Changes the title only if it is still `current`, so that a title the user chose meanwhile
    /// stays. Returns whether it changed; a session that is gone does not.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn replace_session_title(
        &self,
        id: SessionId,
        current: String,
        title: String,
    ) -> Result<bool> {
        self.run(move |connection| {
            let changed = connection.execute(
                "UPDATE sessions SET title = ?3 WHERE id = ?1 AND title = ?2",
                params![id.as_str(), current, title],
            )?;
            Ok(changed > 0)
        })
        .await
    }

    /// Records where the session is in its lifecycle.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn set_session_state(&self, id: SessionId, state: SessionState) -> Result<()> {
        self.update(
            id,
            "UPDATE sessions SET state = ?2,
                updated_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)
             WHERE id = ?1",
            state_text(state),
        )
        .await
    }

    /// What was chosen for other agents in this session only. An agent not
    /// listed uses its default.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn guest_models(&self, id: SessionId) -> Result<BTreeMap<ProviderId, AgentModel>> {
        self.run(move |connection| {
            let models = connection
                .prepare("SELECT provider, model, effort FROM session_guest_models WHERE session_id = ?1")?
                .query_map([id.as_str()], model_from_row)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(models)
        })
        .await
    }

    /// Chooses what another agent uses in this session only.
    ///
    /// # Errors
    ///
    /// Fails if there is no such session or the database cannot be written.
    pub async fn set_guest_model(
        &self,
        id: SessionId,
        agent: ProviderId,
        chosen: AgentModel,
    ) -> Result<()> {
        self.run(move |connection| {
            connection.execute(
                "INSERT OR REPLACE INTO session_guest_models (session_id, provider, model, effort)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    id.as_str(),
                    agent.as_str(),
                    chosen.model.as_str(),
                    chosen.effort.map(effort_text)
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// Stores the value needed to continue the conversation later.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn set_resume_token(&self, id: SessionId, token: ResumeToken) -> Result<()> {
        self.update(
            id,
            "UPDATE sessions SET resume_token = ?2 WHERE id = ?1",
            token.as_str().to_owned(),
        )
        .await
    }

    /// Changes the model, permission mode and effort.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn set_session_settings(
        &self,
        id: SessionId,
        model: ModelId,
        permission_mode: PermissionMode,
        effort: Option<Effort>,
    ) -> Result<()> {
        self.run(move |connection| {
            let changed = connection.execute(
                "UPDATE sessions SET model = ?2, permission_mode = ?3, effort = ?4 WHERE id = ?1",
                params![
                    id.as_str(),
                    model.as_str(),
                    mode_text(permission_mode),
                    effort.map(effort_text)
                ],
            )?;
            found(changed)
        })
        .await
    }

    /// Records the branch checked out in `working_dir` on every session that works there.
    /// Returns one of those that changed, `None` if all of them already had it. Their last
    /// activity is left as it was, so the list keeps its order.
    ///
    /// # Errors
    ///
    /// Fails if the path is not UTF-8 or the database cannot be written.
    pub async fn set_branch(
        &self,
        working_dir: &Path,
        branch: Option<String>,
    ) -> Result<Option<SessionId>> {
        let working_dir = path_text(working_dir)?;
        self.run(move |connection| {
            let mut statement = connection.prepare_cached(
                "UPDATE sessions SET branch = ?2
                 WHERE working_dir = ?1 AND branch IS NOT ?2
                 RETURNING id",
            )?;
            // Every row is stepped through, so the whole update is applied.
            let changed = statement
                .query_map(params![working_dir, branch], |row| row.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(changed.into_iter().next().map(SessionId::new))
        })
        .await
    }

    /// The session of a project that worked last in `dir`, if any.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn latest_session_in(
        &self,
        project: ProjectId,
        dir: PathBuf,
    ) -> Result<Option<SessionRecord>> {
        self.run(move |connection| {
            let mut statement = connection.prepare_cached(
                "SELECT * FROM sessions WHERE project_id = ?1 AND working_dir = ?2
                 ORDER BY updated_at DESC, id DESC LIMIT 1",
            )?;
            Ok(statement
                .query_row(params![project.0, path_text(&dir)?], from_row)
                .optional()?)
        })
        .await
    }

    /// Every folder a session works in, once.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn working_dirs(&self) -> Result<Vec<PathBuf>> {
        self.run(|connection| {
            let mut statement =
                connection.prepare_cached("SELECT DISTINCT working_dir FROM sessions")?;
            let dirs = statement
                .query_map([], |row| row.get::<_, String>(0).map(PathBuf::from))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(dirs)
        })
        .await
    }

    /// Deletes a session and its messages.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn delete_session(&self, id: SessionId) -> Result<()> {
        self.run(move |connection| {
            found(connection.execute("DELETE FROM sessions WHERE id = ?1", [id.as_str()])?)?;
            reclaim(connection);
            Ok(())
        })
        .await
    }

    /// Runs an `UPDATE` with the session id as `?1` and `value` as `?2`.
    async fn update(
        &self,
        id: SessionId,
        sql: &'static str,
        value: impl ToSql + Send + 'static,
    ) -> Result<()> {
        self.run(move |connection| found(connection.execute(sql, params![id.as_str(), value])?))
            .await
    }
}

fn found(changed_rows: usize) -> Result<()> {
    match changed_rows {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn project(storage: &Storage, path: &str) -> ProjectId {
        storage
            .add_project(path.to_owned(), path.into())
            .await
            .expect("project")
            .id
    }

    async fn session(storage: &Storage, project_id: &ProjectId, title: &str) -> SessionRecord {
        storage
            .create_session(NewSession {
                project_id: project_id.clone(),
                title: title.to_owned(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("fake-model"),
                permission_mode: PermissionMode::AcceptEdits,
                effort: None,
                working_dir: "/code".into(),
                branch: None,
            })
            .await
            .expect("session")
    }

    fn titles(sessions: &[SessionRecord]) -> Vec<&str> {
        let mut titles: Vec<_> = sessions.iter().map(|s| s.title.as_str()).collect();
        titles.sort_unstable();
        titles
    }

    #[tokio::test]
    async fn keeps_guest_models_apart_for_each_session() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let project_id = project(&storage, "/code").await;
        let one = session(&storage, &project_id, "One").await.id;
        let two = session(&storage, &project_id, "Two").await.id;
        let guest = ProviderId::new("guest");

        let choice = |model: &str, effort| AgentModel {
            model: ModelId::new(model),
            effort,
        };

        for chosen in [choice("small", None), choice("large", Some(Effort::High))] {
            storage
                .set_guest_model(one.clone(), guest.clone(), chosen)
                .await
                .expect("saves");
        }

        let chosen = storage.guest_models(one.clone()).await.expect("reads");
        assert_eq!(
            chosen,
            [(guest.clone(), choice("large", Some(Effort::High)))].into()
        );
        assert!(storage.guest_models(two).await.expect("reads").is_empty());

        // They go with the session, and cannot outlive it.
        storage.delete_session(one.clone()).await.expect("deletes");
        assert!(
            storage
                .guest_models(one.clone())
                .await
                .expect("reads")
                .is_empty()
        );
        assert!(
            storage
                .set_guest_model(one, guest, choice("small", None))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn survives_reopening_and_settles_interrupted_sessions() {
        let path = std::env::temp_dir().join(format!("kira-storage-{}.db", std::process::id()));
        let id = {
            let storage = Storage::open(&path).await.expect("opens");
            let project_id = project(&storage, "/code").await;
            let id = session(&storage, &project_id, "Fix login").await.id;
            storage
                .set_session_state(id.clone(), SessionState::Working)
                .await
                .expect("updates");
            storage
                .set_resume_token(id.clone(), ResumeToken::new("abc"))
                .await
                .expect("updates");
            id
        };

        let reopened = Storage::open(&path).await.expect("reopens");
        let stored = reopened.session(id).await.expect("is still there");
        drop(reopened);
        std::fs::remove_file(&path).expect("cleans up");

        assert_eq!(stored.title, "Fix login");
        assert_eq!(stored.permission_mode, PermissionMode::AcceptEdits);
        assert_eq!(stored.resume_token, Some(ResumeToken::new("abc")));
        assert_eq!(stored.state, SessionState::Done);
    }

    #[tokio::test]
    async fn filters_by_project_and_searches_titles_literally() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let one = project(&storage, "/one").await;
        let two = project(&storage, "/two").await;
        session(&storage, &one, "Fix 100% CPU").await;
        session(&storage, &one, "Add login").await;
        session(&storage, &two, "Fix login").await;
        let search = |project_id: Option<&ProjectId>, query: &str| {
            storage.sessions(SessionFilter {
                project_id: project_id.cloned(),
                query: Some(query.to_owned()),
                ..SessionFilter::default()
            })
        };

        let by_text = search(None, "LOGIN").await.expect("searches");
        assert_eq!(titles(&by_text.items), ["Add login", "Fix login"]);

        let both = search(Some(&one), "login").await.expect("searches");
        assert_eq!(titles(&both.items), ["Add login"]);

        let wildcard = search(None, "%").await.expect("searches");
        assert_eq!(titles(&wildcard.items), ["Fix 100% CPU"]);
    }

    #[tokio::test]
    async fn keeps_the_branch_a_session_is_created_on() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let id = project(&storage, "/code").await;
        let created = storage
            .create_session(NewSession {
                project_id: id.clone(),
                title: "a".into(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("fake-model"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: "/code".into(),
                branch: Some("feat/1-x".into()),
            })
            .await
            .expect("session");

        let stored = storage.session(created.id).await.expect("reads");
        assert_eq!(stored.branch.as_deref(), Some("feat/1-x"));
        assert_eq!(session(&storage, &id, "b").await.branch, None);
    }

    #[tokio::test]
    async fn updates_the_branch_of_every_session_in_a_folder() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let code = project(&storage, "/code").await;
        let first = session(&storage, &code, "a").await;
        let second = session(&storage, &code, "b").await.id;
        let elsewhere = storage
            .create_session(NewSession {
                project_id: code.clone(),
                title: "c".into(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("fake-model"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: "/worktree".into(),
                branch: None,
            })
            .await
            .expect("session")
            .id;
        let folder = first.working_dir.clone();

        let changed = storage
            .set_branch(&folder, Some("feat/2".into()))
            .await
            .expect("sets");
        assert!(changed.is_some());
        for id in [first.id.clone(), second] {
            let stored = storage.session(id).await.expect("reads");
            assert_eq!(stored.branch.as_deref(), Some("feat/2"));
        }
        let untouched = storage.session(elsewhere).await.expect("reads");
        assert_eq!(untouched.branch, None);
        let stored = storage.session(first.id).await.expect("reads");
        assert_eq!(stored.updated_at, first.updated_at);

        let again = storage.set_branch(&folder, Some("feat/2".into())).await;
        assert_eq!(again.expect("sets"), None);
        // A detached HEAD has no branch.
        assert!(
            storage
                .set_branch(&folder, None)
                .await
                .expect("sets")
                .is_some()
        );
        assert_eq!(storage.working_dirs().await.expect("reads").len(), 2);
    }

    #[tokio::test]
    async fn filters_by_state() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let id = project(&storage, "/code").await;
        let working = session(&storage, &id, "working").await.id;
        let waiting = session(&storage, &id, "waiting").await.id;
        session(&storage, &id, "done").await;
        storage
            .set_session_state(working, SessionState::Working)
            .await
            .expect("sets");
        storage
            .set_session_state(waiting, SessionState::Waiting)
            .await
            .expect("sets");
        let with = |states: Vec<SessionState>| {
            storage.sessions(SessionFilter {
                states,
                ..SessionFilter::default()
            })
        };

        let one = with(vec![SessionState::Working]).await.expect("lists");
        assert_eq!(titles(&one.items), ["working"]);

        let two = with(vec![SessionState::Waiting, SessionState::Done])
            .await
            .expect("lists");
        assert_eq!(titles(&two.items), ["done", "waiting"]);

        let all = with(vec![
            SessionState::Working,
            SessionState::Waiting,
            SessionState::Done,
        ])
        .await
        .expect("lists");
        assert_eq!(all.items.len(), 3);

        let any = with(Vec::new()).await.expect("lists");
        assert_eq!(any.items.len(), 3);
    }

    #[tokio::test]
    async fn counts_sessions_in_each_state() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let one = project(&storage, "/one").await;
        let two = project(&storage, "/two").await;
        let empty = project(&storage, "/empty").await;
        let working = session(&storage, &one, "a").await.id;
        session(&storage, &one, "b").await;
        let waiting = session(&storage, &two, "c").await.id;
        for (id, state) in [
            (working, SessionState::Working),
            (waiting, SessionState::Waiting),
        ] {
            storage.set_session_state(id, state).await.expect("sets");
        }

        for (project, waiting, working, done) in [
            (None, 1, 1, 1),
            (Some(one), 0, 1, 1),
            (Some(two), 1, 0, 0),
            (Some(empty), 0, 0, 0),
        ] {
            let expected = SessionCounts {
                waiting,
                working,
                done,
            };
            let counts = storage.session_counts(project).await.expect("counts");
            assert_eq!(counts, expected);
        }
    }

    #[tokio::test]
    async fn pages_without_skipping_or_repeating() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let id = project(&storage, "/code").await;
        for title in ["a", "b", "c", "d", "e"] {
            session(&storage, &id, title).await;
        }

        let mut seen = Vec::new();
        let mut pages = 0;
        let mut after = None;
        loop {
            let page = storage
                .sessions(SessionFilter {
                    after,
                    limit: 2,
                    ..SessionFilter::default()
                })
                .await
                .expect("lists");
            seen.extend(page.items);
            pages += 1;
            after = page.next;
            if after.is_none() {
                break;
            }
        }

        assert_eq!(pages, 3);
        assert_eq!(titles(&seen), ["a", "b", "c", "d", "e"]);
    }

    #[tokio::test]
    async fn removing_a_project_removes_its_sessions() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let id = project(&storage, "/code").await;
        let session_id = session(&storage, &id, "a").await.id;

        storage.remove_project(id).await.expect("removes");

        assert!(matches!(
            storage.session(session_id).await,
            Err(Error::NotFound)
        ));
    }
}
