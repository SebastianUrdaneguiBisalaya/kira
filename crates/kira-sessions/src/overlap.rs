//! Sessions of a project that change the same files in different folders.

use std::{
    collections::HashSet,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use kira_core::SessionId;
use kira_git::Repository;
use kira_storage::SessionFilter;
use serde::{Deserialize, Serialize};

use crate::{Result, SessionManager};

/// Sessions idle for longer are taken as finished work.
const RECENT: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Latest sessions looked at, and folders compared: each one runs git.
const MAX_SESSIONS: u32 = 50;
const MAX_FOLDERS: usize = 8;

/// Another session that changed files this one changed too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    /// The other session, the latest one in its folder.
    pub session: SessionId,
    /// Its title.
    pub title: String,
    /// The files, from the top of the repository. Never empty.
    pub files: Vec<String>,
}

impl SessionManager {
    /// The recent sessions of the same project that changed, in another folder, files that this
    /// session changed too. Empty without git. It only reads, and a folder that cannot be read
    /// is left out: this is a warning, not a check.
    ///
    /// # Errors
    ///
    /// Fails if the sessions cannot be read.
    pub async fn overlaps(&self, id: &SessionId) -> Result<Vec<Overlap>> {
        let storage = &self.shared.storage;
        let session = storage.session(id.clone()).await?;
        let Ok(repository) = Repository::open(&session.working_dir).await else {
            return Ok(Vec::new());
        };
        let filter = SessionFilter {
            project_id: Some(session.project_id),
            limit: MAX_SESSIONS,
            ..SessionFilter::default()
        };
        let oldest = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .saturating_sub(RECENT);
        let oldest = i64::try_from(oldest.as_millis()).unwrap_or(i64::MAX);

        // Changes in a shared folder cannot be told apart, so each folder counts once.
        let mut folders = HashSet::from([session.working_dir]);
        let mut overlaps = Vec::new();
        for other in storage.sessions(filter).await?.items {
            if other.updated_at < oldest || folders.len() > MAX_FOLDERS {
                break;
            }
            if !folders.insert(other.working_dir.clone()) {
                continue;
            }
            let Ok(tree) = Repository::open(&other.working_dir).await else {
                continue;
            };
            if tree.root() == repository.root() {
                continue;
            }
            match repository.overlap(&tree).await {
                Ok(files) if !files.is_empty() => overlaps.push(Overlap {
                    session: other.id,
                    title: other.title,
                    files,
                }),
                _ => {}
            }
        }
        Ok(overlaps)
    }
}
