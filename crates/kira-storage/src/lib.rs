//! Local persistence: projects, sessions, their messages and usage
//! in one SQLite file.
//!
//! No credential or secret is ever stored here.

#![warn(missing_docs)]

mod error;
mod extensions;
mod limits;
mod messages;
mod migrations;
mod projects;
mod restore_points;
mod sessions;
mod settings;
mod usage;

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use rusqlite::Connection;

pub use error::{Error, Result};
pub use extensions::{MAX_EXTENSIONS, TurnExtensions};
pub use limits::ProviderLimits;
pub use messages::StoredMessage;
pub use projects::{Project, ProjectId};
pub use restore_points::{MAX_RESTORE_POINTS, RestorePoint};
pub use sessions::{NewSession, ProjectSessions, SessionCursor, SessionFilter, SessionRecord};
pub use settings::{
    CodeFont, FontSize, HeadingFont, HeatmapPalette, InterfaceFont, Locale, SessionChoice,
    Settings, Theme, Tint,
};
pub use usage::ContextUse;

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
        // WAL survives crashes and lets reads proceed during writes.
        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        migrations::run(&mut connection)?;
        sessions::settle_interrupted(&connection)?;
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

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Interrupted)?
}
