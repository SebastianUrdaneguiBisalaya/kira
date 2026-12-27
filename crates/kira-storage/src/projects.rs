//! Projects: the folders the user works in.

use std::path::{Path, PathBuf};

use rusqlite::{Row, params};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, Storage, reclaim};

/// Identifier of a project.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
pub struct ProjectId(pub String);

/// A folder added to Kira.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    /// Identifier.
    pub id: ProjectId,
    /// Display name.
    pub name: String,
    /// Folder on disk.
    pub path: PathBuf,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    /// Which color identifies it: a number no other project has, and which never changes.
    pub color: u32,
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: ProjectId(row.get("id")?),
        name: row.get("name")?,
        path: row.get::<_, String>("path")?.into(),
        created_at: row.get("created_at")?,
        color: row.get("color")?,
    })
}

pub(crate) fn path_text(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::InvalidPath(path.to_owned()))
}

impl Storage {
    /// Adds a folder. Adding one that is already there returns it unchanged.
    ///
    /// # Errors
    ///
    /// Fails if the path is not UTF-8 or the database cannot be written.
    pub async fn add_project(&self, name: String, path: PathBuf) -> Result<Project> {
        let path = path_text(&path)?;
        self.run(move |connection| {
            Ok(connection.query_row(
                "INSERT INTO projects (name, path, color)
                 VALUES (?1, ?2, (SELECT ifnull(MAX(color) + 1, 0) FROM projects))
                 ON CONFLICT (path) DO UPDATE SET path = excluded.path
                 RETURNING *",
                params![name, path],
                from_row,
            )?)
        })
        .await
    }

    /// All projects, sorted by name. The user adds them by hand, so the list
    /// stays small enough to load whole.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn projects(&self) -> Result<Vec<Project>> {
        self.run(|connection| {
            let mut statement = connection
                .prepare_cached("SELECT * FROM projects ORDER BY name COLLATE NOCASE, id")?;
            let projects = statement
                .query_map([], from_row)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(projects)
        })
        .await
    }

    /// Forgets a project and its history. Files on disk are not touched.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such project.
    pub async fn remove_project(&self, id: ProjectId) -> Result<()> {
        self.run(move |connection| {
            match connection.execute("DELETE FROM projects WHERE id = ?1", [id.0])? {
                0 => Err(Error::NotFound),
                _ => {
                    reclaim(connection);
                    Ok(())
                }
            }
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn projects_keep_a_color_of_their_own() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let add = async |name: &str| {
            let added = storage.add_project(name.into(), format!("/{name}").into());
            added.await.expect("adds")
        };
        let (one, two) = (add("one").await, add("two").await);
        assert_eq!((one.color, two.color), (0, 1));

        storage.remove_project(one.id).await.expect("removes");
        assert_eq!(add("three").await.color, 2);
        assert_eq!(add("two").await, two);
    }

    #[tokio::test]
    async fn adds_each_folder_once_and_removes_it() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let first = storage
            .add_project("kira".into(), "/code/kira".into())
            .await
            .expect("adds");
        let again = storage
            .add_project("other name".into(), "/code/kira".into())
            .await
            .expect("returns the existing one");

        assert_eq!(first, again);
        assert_eq!(
            storage.projects().await.expect("lists"),
            std::slice::from_ref(&first)
        );

        storage
            .remove_project(first.id.clone())
            .await
            .expect("removes");
        assert!(storage.projects().await.expect("lists").is_empty());
        assert!(matches!(
            storage.remove_project(first.id).await,
            Err(Error::NotFound)
        ));
    }
}
