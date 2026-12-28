//! Local persistence: projects, sessions, their messages and usage
//! in one SQLite file.
//!
//! No credential or secret is ever stored here.

#![warn(missing_docs)]

mod data;
mod error;
mod extensions;
mod history;
mod limits;
mod messages;
mod migrations;
mod projects;
mod restore_points;
mod sessions;
mod settings;
mod statistics;
mod tasks;
mod usage;

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use rusqlite::Connection;

pub use error::{Error, Result};
pub use extensions::{MAX_EXTENSIONS, TurnExtensions};
pub use history::{Turn, TurnResult};
pub use limits::ProviderLimits;
pub use messages::{Fragment, MessageMatch, StoredMessage};
pub use projects::{Project, ProjectId};
pub use restore_points::{MAX_RESTORE_POINTS, RestorePoint};
pub use sessions::{NewSession, SessionCounts, SessionCursor, SessionFilter, SessionRecord};
pub use settings::{
    AgentModel, CodeFont, FontSize, HeadingFont, HeatmapPalette, InterfaceFont, Locale,
    SessionChoice, Settings, Theme, Tint,
};
pub use statistics::{
    Activity, ActivityDay, ModelSpent, PastProject, Period, ProjectSpent, Spent, Statistics,
    StatisticsRange, TurnResults, WeekHour,
};
pub use tasks::{NewTask, TaskRecord, TaskState, TaskSummary, WorkingTask};
pub use usage::ContextUse;

/// SQLite's number for `auto_vacuum = INCREMENTAL`.
const INCREMENTAL: i64 = 2;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Handle to the database. Cloning it is cheap and shares one connection.
#[derive(Clone, Debug)]
pub struct Storage {
    connection: Arc<Mutex<Connection>>,
}

impl Storage {
    /// Opens the database at `path`, creating or upgrading it as needed.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be opened, or was written by a newer Kira.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_owned();
        blocking(move || Self::prepare(Connection::open(path)?)).await
    }

    /// Opens an empty database that lives in memory, for tests.
    ///
    /// # Errors
    ///
    /// Fails if SQLite cannot be initialized.
    pub async fn open_in_memory() -> Result<Self> {
        blocking(|| Self::prepare(Connection::open_in_memory()?)).await
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        // `auto_vacuum` applies to a new file; an older one changes in `reclaim`.
        // WAL survives crashes and lets reads proceed during writes.
        connection.execute_batch(
            "PRAGMA auto_vacuum = INCREMENTAL;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        migrations::run(&mut connection)?;
        sessions::settle_interrupted(&connection)?;
        tasks::settle_interrupted(&connection)?;
        limits::expire(&connection, None)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// Runs `work` on the blocking pool, so SQLite never stalls the async
    /// runtime.
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let connection = Arc::clone(&self.connection);
        // A poisoned lock is safe to reuse: an unfinished transaction rolls
        // back when dropped.
        blocking(move || work(&mut connection.lock().unwrap_or_else(PoisonError::into_inner))).await
    }
}

/// Returns the space of deleted rows to the disk. The rows are already gone, so a failure, such
/// as a full disk, only leaves the file as large as it was.
fn reclaim(connection: &Connection) {
    if let Err(error) = try_reclaim(connection) {
        eprintln!("could not shrink the database: {error}");
    }
}

fn try_reclaim(connection: &Connection) -> rusqlite::Result<()> {
    let mode: i64 = connection.query_row("PRAGMA auto_vacuum", [], |row| row.get(0))?;
    if mode == INCREMENTAL {
        // Each step frees one page.
        let mut statement = connection.prepare("PRAGMA incremental_vacuum")?;
        let mut rows = statement.query([])?;
        while rows.next()?.is_some() {}
    } else {
        // A file from before this setting is rewritten once to adopt it.
        connection.execute_batch("PRAGMA auto_vacuum = INCREMENTAL; VACUUM;")?;
    }
    // The file shrinks when the log is written back to it.
    connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Interrupted)?
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use kira_core::{Message, ModelId, PermissionMode, ProviderId, Role};

    use super::*;

    /// Fills a project with history and removes it. Returns the file size before and after.
    async fn sizes_around_removal(path: &Path) -> (u64, u64) {
        let storage = Storage::open(path).await.expect("opens");
        let project = storage
            .add_project("p".into(), "/p".into())
            .await
            .expect("project");
        let session = storage
            .create_session(NewSession {
                project_id: project.id.clone(),
                title: "t".into(),
                provider: ProviderId::new("test"),
                model: ModelId::new("m"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: "/p".into(),
                branch: None,
            })
            .await
            .expect("session");
        for _ in 0..50 {
            let message = Message {
                role: Role::User,
                text: "x".repeat(20_000),
            };
            storage
                .append_message(session.id.clone(), message)
                .await
                .expect("message");
        }
        let size = || fs::metadata(path).expect("file").len();
        storage
            .run(|connection| {
                Ok(connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?)
            })
            .await
            .expect("checkpoint");
        let before = size();
        storage.remove_project(project.id).await.expect("removes");
        let after = size();
        assert!(storage.projects().await.expect("still works").is_empty());
        (before, after)
    }

    #[tokio::test]
    async fn removing_a_project_shrinks_the_file() {
        let root = env::temp_dir().join(format!("kira-reclaim-{}", std::process::id()));
        fs::create_dir_all(&root).expect("folder");
        let old = root.join("old.db");
        // A file from before the setting keeps its mode until something is deleted.
        Connection::open(&old)
            .expect("opens")
            .execute_batch("PRAGMA auto_vacuum = NONE; CREATE TABLE made_before (id INTEGER);")
            .expect("creates");

        let fresh = sizes_around_removal(&root.join("new.db")).await;
        let converted = sizes_around_removal(&old).await;
        let again = sizes_around_removal(&old).await;
        let _ = fs::remove_dir_all(&root);

        for (before, after) in [fresh, converted, again] {
            assert!(before > 1_000_000, "{before}");
            assert!(after < before / 2, "{before} -> {after}");
        }
    }
}
