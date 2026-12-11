//! The user's preferences.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Result, Storage};

/// What the user can turn on and off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Notify when a session finishes or needs approval, and about new issues
    /// and pull requests.
    pub notifications: bool,
    /// Look for new issues and pull requests every minute.
    pub github_check: bool,
    /// Editor to open projects in, if one was chosen.
    pub editor: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notifications: true,
            github_check: true,
            editor: None,
        }
    }
}

impl Storage {
    /// The saved preferences, or the defaults.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn settings(&self) -> Result<Settings> {
        self.run(|connection| {
            let saved = connection
                .query_row(
                    "SELECT notifications, github_check, editor FROM settings",
                    [],
                    |row| {
                        Ok(Settings {
                            notifications: row.get(0)?,
                            github_check: row.get(1)?,
                            editor: row.get(2)?,
                        })
                    },
                )
                .optional()?;
            Ok(saved.unwrap_or_default())
        })
        .await
    }

    /// Replaces the preferences.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_settings(&self, settings: Settings) -> Result<()> {
        self.run(move |connection| {
            connection.execute(
                "INSERT OR REPLACE INTO settings (id, notifications, github_check, editor)
                 VALUES (1, ?1, ?2, ?3)",
                params![
                    settings.notifications,
                    settings.github_check,
                    settings.editor
                ],
            )?;
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn starts_with_defaults_and_keeps_the_latest_choice() {
        let storage = Storage::open_in_memory().await.expect("opens");
        assert_eq!(
            storage.settings().await.expect("reads"),
            Settings::default()
        );

        for editor in ["zed", "cursor"] {
            let chosen = Settings {
                notifications: false,
                github_check: false,
                editor: Some(editor.into()),
            };
            storage.save_settings(chosen.clone()).await.expect("saves");
            assert_eq!(storage.settings().await.expect("reads"), chosen);
        }
    }
}
