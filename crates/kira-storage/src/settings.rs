//! The user's preferences.

use rusqlite::{
    OptionalExtension, params,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Result, Storage};

/// The colors of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Dark text on a light background.
    Light,
    /// Light text on a dark background.
    #[default]
    Dark,
}

/// A language the interface is translated into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Locale {
    /// English.
    En,
    /// Spanish.
    Es,
}

/// Stores a choice as a short readable word.
macro_rules! as_text {
    ($type:ty { $($variant:path => $text:literal),+ }) => {
        impl ToSql for $type {
            fn to_sql(&self, assign: Assign) -> rusqlite::Result<()> {
                match self {
                    $($variant => $text,)+
                }
                .to_sql(assign)
            }
        }

        impl FromSql for $type {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok($variant),)+
                    _ => Err(FromSqlError::InvalidType),
                }
            }
        }
    };
}

as_text!(Theme { Theme::Light => "light", Theme::Dark => "dark" });
as_text!(Locale { Locale::En => "en", Locale::Es => "es" });

/// What the user can choose.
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
    /// Colors of the interface.
    pub theme: Theme,
    /// Chosen language. `None` follows the system.
    pub locale: Option<Locale>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notifications: true,
            github_check: true,
            editor: None,
            theme: Theme::default(),
            locale: None,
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
                    "SELECT notifications, github_check, editor, theme, locale FROM settings",
                    [],
                    |row| {
                        Ok(Settings {
                            notifications: row.get(0)?,
                            github_check: row.get(1)?,
                            editor: row.get(2)?,
                            theme: row.get(3)?,
                            locale: row.get(4)?,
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
                "INSERT OR REPLACE INTO settings
                     (id, notifications, github_check, editor, theme, locale)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5)",
                params![
                    settings.notifications,
                    settings.github_check,
                    settings.editor,
                    settings.theme,
                    settings.locale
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

        for (editor, theme, locale) in [
            ("zed", Theme::Light, Some(Locale::Es)),
            ("cursor", Theme::Dark, None),
        ] {
            let chosen = Settings {
                notifications: false,
                github_check: false,
                editor: Some(editor.into()),
                theme,
                locale,
            };
            storage.save_settings(chosen.clone()).await.expect("saves");
            assert_eq!(storage.settings().await.expect("reads"), chosen);
        }
    }
}
