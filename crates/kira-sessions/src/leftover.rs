//! Worktrees no session uses, left behind by projects removed before Kira cleaned them up.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use kira_git::{Removal, Repository, Worktree};
use serde::{Deserialize, Serialize};
use tokio::task::spawn_blocking;

use crate::{Error, Result, SessionManager};

/// What deleting a leftover worktree would lose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum LeftoverState {
    /// Nothing that git tracks.
    Clean,
    /// Uncommitted changes, or commits on no branch.
    Unsaved,
    /// Its repository is gone or cannot be read, so nobody can tell.
    Unknown,
}

/// A worktree Kira created that no session uses anymore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverWorktree {
    /// Its folder.
    pub path: PathBuf,
    /// Its branch, or its folder's name when it has none.
    pub name: String,
    /// Name of the folder of the repository it belongs to, if it can be read.
    pub project: Option<String>,
    /// Space its files take, in bytes.
    pub size: u64,
    /// What deleting it would lose.
    pub state: LeftoverState,
}

impl SessionManager {
    /// The worktrees in `root`, where Kira creates them, that no session uses. `root` holds one
    /// folder per project, with the worktrees inside.
    ///
    /// # Errors
    ///
    /// Fails if git is not installed or the folders cannot be read.
    pub async fn leftover_worktrees(&self, root: &Path) -> Result<Vec<LeftoverWorktree>> {
        let used = self.used_folders().await?;
        let mut leftovers = Vec::new();
        for path in blocking({
            let root = root.to_path_buf();
            move || worktree_folders(&root)
        })
        .await?
        {
            if is_used(&used, &path) {
                continue;
            }
            let folder_name = name_of(&path);
            let (name, project, state) = match open(&path).await? {
                Some((repository, worktree)) => {
                    let state = match repository.check_worktree_removal(&path).await {
                        Ok(()) => LeftoverState::Clean,
                        Err(
                            kira_git::Error::UncommittedChanges
                            | kira_git::Error::UnreferencedCommits,
                        ) => LeftoverState::Unsaved,
                        Err(_) => LeftoverState::Unknown,
                    };
                    let project = name_of(repository.root());
                    (worktree.branch.unwrap_or(folder_name), Some(project), state)
                }
                None => (folder_name, None, LeftoverState::Unknown),
            };
            leftovers.push(LeftoverWorktree {
                size: size(path.clone()).await?,
                path,
                name,
                project,
                state,
            });
        }
        Ok(leftovers)
    }

    /// Deletes a worktree listed by [`leftover_worktrees`](Self::leftover_worktrees). Its branch
    /// and commits stay.
    ///
    /// # Errors
    ///
    /// [`Error::NotLeftover`] if the folder is not one Kira created in `root` or a session uses
    /// it. With [`Removal::Safe`], fails if work would be lost or its repository cannot be read.
    /// Pass [`Removal::DiscardChanges`] only after the user confirmed it.
    pub async fn remove_leftover_worktree(
        &self,
        root: &Path,
        path: &Path,
        removal: Removal,
    ) -> Result<()> {
        // Compared with what is really there: the path comes from outside.
        let folders = blocking({
            let root = root.to_path_buf();
            move || worktree_folders(&root)
        })
        .await?;
        if !folders.iter().any(|folder| folder == path)
            || is_used(&self.used_folders().await?, path)
        {
            return Err(Error::NotLeftover);
        }
        match open(path).await? {
            Some((repository, _)) => repository.remove_worktree(path, removal).await?,
            None if removal == Removal::Safe => {
                return Err(kira_git::Error::NotARepository(path.to_path_buf()).into());
            }
            None => {
                let path = path.to_path_buf();
                blocking(move || fs::remove_dir_all(path)).await?;
            }
        }
        if let Some(project) = path.parent().map(Path::to_path_buf) {
            // Only succeeds once the project has no worktrees left.
            let _ = blocking(move || fs::remove_dir(project)).await;
        }
        Ok(())
    }

    /// The folders sessions and their tasks work in, resolved.
    async fn used_folders(&self) -> Result<Vec<PathBuf>> {
        let mut folders = self.shared.storage.working_dirs().await?;
        folders.extend(self.shared.storage.all_task_worktrees().await?);
        blocking(move || {
            Ok(folders
                .into_iter()
                .filter_map(|folder| folder.canonicalize().ok())
                .collect())
        })
        .await
    }
}

/// Whether a session works in this folder. One that cannot be resolved counts as used.
fn is_used(used: &[PathBuf], path: &Path) -> bool {
    path.canonicalize()
        .map_or(true, |path| used.contains(&path))
}

/// The repository a worktree belongs to, opened at its main folder, and the worktree. `None` if
/// the folder is not the top of a worktree git can read.
async fn open(path: &Path) -> Result<Option<(Repository, Worktree)>> {
    let resolved = path.canonicalize().map_err(kira_git::Error::from)?;
    let is_path = |found: &Path| found.canonicalize().is_ok_and(|found| found == resolved);
    let tree = match Repository::open(path).await {
        // Without its own link to a repository, git finds one that contains the folder.
        Ok(tree) if is_path(tree.root()) => tree,
        Ok(_) | Err(kira_git::Error::NotARepository(_)) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let Ok(worktrees) = tree.worktrees().await else {
        return Ok(None);
    };
    let main = worktrees.iter().find(|tree| tree.main);
    let Some(main) = main.map(|tree| tree.path.clone()) else {
        return Ok(None);
    };
    let linked = worktrees
        .into_iter()
        .find(|tree| !tree.main && is_path(&tree.path));
    Ok(Repository::open(&main).await.ok().zip(linked))
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Every `<root>/<project>/<worktree>` folder. Links are not followed. The paths are not
/// resolved: on Windows that gives them a prefix git may not accept.
fn worktree_folders(root: &Path) -> io::Result<Vec<PathBuf>> {
    let projects = match folders_in(root) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        projects => projects?,
    };
    let mut found = Vec::new();
    for project in projects {
        found.extend(folders_in(&project)?);
    }
    found.sort_unstable();
    Ok(found)
}

fn folders_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            folders.push(entry.path());
        }
    }
    Ok(folders)
}

/// Tells the thread that adds up a folder to stop when nobody waits for it.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Bytes of the files in a folder. What cannot be read is not counted.
async fn size(path: PathBuf) -> Result<u64> {
    let stop = StopOnDrop(Arc::default());
    let stopped = Arc::clone(&stop.0);
    blocking(move || {
        let mut total = 0;
        let mut pending = vec![path];
        while let Some(dir) = pending.pop() {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if stopped.load(Ordering::Relaxed) {
                    return Ok(total);
                }
                match entry.metadata() {
                    Ok(data) if data.is_dir() => pending.push(entry.path()),
                    Ok(data) => total += data.len(),
                    Err(_) => {}
                }
            }
        }
        Ok(total)
    })
    .await
}

/// Runs file work off the async runtime.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T> {
    let done = spawn_blocking(work).await;
    Ok(done
        .map_err(|_| Error::Interrupted)?
        .map_err(kira_git::Error::from)?)
}
