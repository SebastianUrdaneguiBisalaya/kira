//! The user's preferences.

use kira_core::{ModelId, PermissionMode, ProviderId};
use rusqlite::{
    OptionalExtension, params,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Result, Storage,
    sessions::{mode_from_text, mode_text},
};

/// The colors of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Dark text on a light background.
    Light,
    /// Light text on a dark background.
    #[default]
    Dark,
    /// Whichever the operating system uses, following its changes.
    System,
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

as_text!(Theme { Theme::Light => "light", Theme::Dark => "dark", Theme::System => "system" });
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
    /// Provider of `session_model`.
    pub session_provider: Option<ProviderId>,
    /// Model new sessions start with, if one was chosen.
    pub session_model: Option<ModelId>,
    /// Permission mode new sessions start with.
    pub session_permission_mode: PermissionMode,
    /// Onboarding was completed, so it is not shown again.
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notifications: true,
            github_check: true,
            editor: None,
            theme: Theme::default(),
            locale: None,
            session_provider: None,
            session_model: None,
            session_permission_mode: PermissionMode::Ask,
            onboarded: false,
        }
    }
}

/// The provider, model and permission mode a new session starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionChoice {
    /// Agent that runs the session.
    pub provider: ProviderId,
    /// Model of that provider.
    pub model: ModelId,
    /// How tool calls are approved.
    pub permission_mode: PermissionMode,
}

impl Settings {
    /// Completes what the user chose for a new session with the saved
    /// defaults. The default model is only used with its own provider, since
    /// model ids mean nothing to another one. `None` when no model is known.
    pub fn session_choice(
        &self,
        provider: Option<ProviderId>,
        model: Option<ModelId>,
        permission_mode: Option<PermissionMode>,
    ) -> Option<SessionChoice> {
        let provider = provider.or_else(|| self.session_provider.clone())?;
        let model = model.or_else(|| {
            (self.session_provider.as_ref() == Some(&provider))
                .then(|| self.session_model.clone())
                .flatten()
        })?;
        Some(SessionChoice {
            provider,
            model,
            permission_mode: permission_mode.unwrap_or(self.session_permission_mode),
        })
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
                    "SELECT notifications, github_check, editor, theme, locale,
                            session_provider, session_model, session_permission_mode, onboarded
                     FROM settings",
                    [],
                    |row| {
                        Ok(Settings {
                            notifications: row.get(0)?,
                            github_check: row.get(1)?,
                            editor: row.get(2)?,
                            theme: row.get(3)?,
                            locale: row.get(4)?,
                            session_provider: row.get::<_, Option<String>>(5)?.map(ProviderId::new),
                            session_model: row.get::<_, Option<String>>(6)?.map(ModelId::new),
                            session_permission_mode: mode_from_text(&row.get::<_, String>(7)?)?,
                            onboarded: row.get(8)?,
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
                     (id, notifications, github_check, editor, theme, locale,
                      session_provider, session_model, session_permission_mode, onboarded)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    settings.notifications,
                    settings.github_check,
                    settings.editor,
                    settings.theme,
                    settings.locale,
                    settings.session_provider.as_ref().map(ProviderId::as_str),
                    settings.session_model.as_ref().map(ModelId::as_str),
                    mode_text(settings.session_permission_mode),
                    settings.onboarded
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

    #[test]
    fn new_sessions_fall_back_to_the_saved_defaults() {
        let claude = ProviderId::new("claude");
        let other = ProviderId::new("other");
        let settings = Settings {
            session_provider: Some(claude.clone()),
            session_model: Some(ModelId::new("opus")),
            session_permission_mode: PermissionMode::Plan,
            ..Settings::default()
        };

        let defaults = settings.session_choice(None, None, None);
        assert_eq!(
            defaults,
            Some(SessionChoice {
                provider: claude.clone(),
                model: ModelId::new("opus"),
                permission_mode: PermissionMode::Plan,
            })
        );

        let chosen = settings.session_choice(
            Some(claude),
            Some(ModelId::new("sonnet")),
            Some(PermissionMode::Ask),
        );
        assert_eq!(
            chosen.map(|choice| choice.model),
            Some(ModelId::new("sonnet"))
        );

        // Another provider's model is never assumed.
        assert_eq!(
            settings.session_choice(Some(other.clone()), None, None),
            None
        );
        assert_eq!(
            settings
                .session_choice(Some(other), Some(ModelId::new("m")), None)
                .map(|choice| choice.permission_mode),
            Some(PermissionMode::Plan)
        );
        assert_eq!(Settings::default().session_choice(None, None, None), None);
    }

    #[tokio::test]
    async fn starts_with_defaults_and_keeps_the_latest_choice() {
        let storage = Storage::open_in_memory().await.expect("opens");
        assert_eq!(
            storage.settings().await.expect("reads"),
            Settings::default()
        );

        for (editor, theme, locale, model, mode) in [
            (
                "zed",
                Theme::Light,
                Some(Locale::Es),
                Some("opus"),
                PermissionMode::Plan,
            ),
            ("cursor", Theme::Dark, None, None, PermissionMode::Ask),
            (
                "vscode",
                Theme::System,
                Some(Locale::En),
                Some("sonnet"),
                PermissionMode::AcceptEdits,
            ),
        ] {
            let chosen = Settings {
                notifications: false,
                github_check: false,
                editor: Some(editor.into()),
                theme,
                locale,
                session_provider: model.map(|_| ProviderId::new("claude")),
                session_model: model.map(ModelId::new),
                session_permission_mode: mode,
                onboarded: true,
            };
            storage.save_settings(chosen.clone()).await.expect("saves");
            assert_eq!(storage.settings().await.expect("reads"), chosen);
        }
    }
}
