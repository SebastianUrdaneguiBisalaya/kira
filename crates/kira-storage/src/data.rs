//! The space the database takes, and deleting what outlives the projects.

use std::{fs, io, path::Path};

use crate::{Result, Storage, reclaim};

impl Storage {
    /// Bytes the database takes on disk, with what is not yet written back to its main file.
    ///
    /// # Errors
    ///
    /// Fails if the size of a file cannot be read.
    pub async fn size(&self) -> Result<u64> {
        self.run(|connection| {
            // One in memory has no file.
            let Some(path) = connection.path().filter(|path| !path.is_empty()) else {
                return Ok(0);
            };
            ["", "-wal", "-shm"].iter().try_fold(0, |total, suffix| {
                Ok(total + file_size(Path::new(&format!("{path}{suffix}")))?)
            })
        })
        .await
    }

    /// Forgets how the agents were used, in every project. What each session spent stays with it.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn delete_statistics(&self) -> Result<()> {
        self.run(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute("DELETE FROM turn_history", [])?;
            transaction.execute("DELETE FROM extension_history", [])?;
            transaction.commit()?;
            reclaim(connection);
            Ok(())
        })
        .await
    }

    /// Forgets the limits every provider reported.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn delete_usage_limits(&self) -> Result<()> {
        self.run(|connection| {
            connection.execute("DELETE FROM usage_limits", [])?;
            Ok(())
        })
        .await
    }
}

/// SQLite creates and deletes the files next to the main one as it needs them.
fn file_size(path: &Path) -> io::Result<u64> {
    match fs::metadata(path) {
        Ok(file) => Ok(file.len()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    #[tokio::test]
    async fn deleting_the_statistics_shrinks_the_database() {
        let root = env::temp_dir().join(format!("kira-data-{}", std::process::id()));
        fs::create_dir_all(&root).expect("folder");
        let storage = Storage::open(root.join("kira.db")).await.expect("opens");
        storage
            .run(|connection| {
                Ok(connection.execute_batch(
                    "WITH RECURSIVE step(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM step WHERE n < 9000)
                     INSERT INTO turn_history
                        (project_name, project_path, provider, model, input_tokens, output_tokens,
                         cached_input_tokens)
                     SELECT 'code', '/a/long/enough/path/to/fill/some/pages', 'p', 'm', 1, 1, 1
                     FROM step;",
                )?)
            })
            .await
            .expect("fills");

        let before = storage.size().await.expect("reads");
        storage.delete_statistics().await.expect("deletes");
        let after = storage.size().await.expect("reads");
        let left = storage.latest_turns(1).await.expect("reads");
        drop(storage);
        let _ = fs::remove_dir_all(&root);

        assert!(left.is_empty());
        assert!(after > 0 && after < before / 2, "{before} -> {after}");
    }

    #[tokio::test]
    async fn a_database_in_memory_takes_no_disk() {
        let storage = Storage::open_in_memory().await.expect("opens");
        assert_eq!(storage.size().await.expect("reads"), 0);
    }
}
