//! The user's preferences.

use std::collections::BTreeMap;

use kira_core::{DictationLanguage, DictationModel, Effort, ModelId, PermissionMode, ProviderId};
use rusqlite::{
    OptionalExtension, Row, params,
    types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Result, Storage,
    sessions::{effort_from_text, effort_text, mode_from_text, mode_text, unknown_value},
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

/// The typeface of the interface text. All are bundled with the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum InterfaceFont {
    /// Manrope.
    #[default]
    Manrope,
    /// Inter.
    Inter,
    /// Geist.
    Geist,
}

/// The typeface of code and the terminal. All are bundled with the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CodeFont {
    /// Cascadia Code.
    #[default]
    CascadiaCode,
    /// JetBrains Mono.
    JetBrainsMono,
    /// Geist Mono.
    GeistMono,
}

/// The typeface of headings. All are bundled with the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HeadingFont {
    /// Space Grotesk.
    #[default]
    SpaceGrotesk,
    /// Cascadia Code.
    CascadiaCode,
    /// Manrope.
    Manrope,
    /// Inter.
    Inter,
    /// Geist.
    Geist,
}

/// How large the interface text is. A few steps, so the layout stays tested.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FontSize {
    /// 90 % of the default.
    Small,
    /// The default size.
    #[default]
    Medium,
    /// 110 % of the default.
    Large,
    /// 125 % of the default.
    ExtraLarge,
}

/// The colors of the contribution heatmap of the GitHub profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HeatmapPalette {
    /// Shades of green.
    #[default]
    Green,
    /// Shades of blue.
    Blue,
    /// Shades of purple.
    Purple,
    /// Shades of orange.
    Orange,
}

/// The color that tints the interface, in both light and dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Tint {
    /// No tint: grays only.
    #[default]
    Neutral,
    /// Rose.
    Rose,
    /// Coral.
    Coral,
    /// Sand.
    Sand,
    /// Lime.
    Lime,
    /// Green.
    Green,
    /// Teal.
    Teal,
    /// Blue.
    Blue,
    /// Indigo.
    Indigo,
    /// Lavender.
    Lavender,
    /// Plum.
    Plum,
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
as_text!(InterfaceFont {
    InterfaceFont::Manrope => "manrope",
    InterfaceFont::Inter => "inter",
    InterfaceFont::Geist => "geist"
});
as_text!(CodeFont {
    CodeFont::CascadiaCode => "cascadia-code",
    CodeFont::JetBrainsMono => "jetbrains-mono",
    CodeFont::GeistMono => "geist-mono"
});
as_text!(HeadingFont {
    HeadingFont::SpaceGrotesk => "space-grotesk",
    HeadingFont::CascadiaCode => "cascadia-code",
    HeadingFont::Manrope => "manrope",
    HeadingFont::Inter => "inter",
    HeadingFont::Geist => "geist"
});
as_text!(FontSize {
    FontSize::Small => "small",
    FontSize::Medium => "medium",
    FontSize::Large => "large",
    FontSize::ExtraLarge => "extra-large"
});
as_text!(HeatmapPalette {
    HeatmapPalette::Green => "green",
    HeatmapPalette::Blue => "blue",
    HeatmapPalette::Purple => "purple",
    HeatmapPalette::Orange => "orange"
});
as_text!(Tint {
    Tint::Neutral => "neutral",
    Tint::Rose => "rose",
    Tint::Coral => "coral",
    Tint::Sand => "sand",
    Tint::Lime => "lime",
    Tint::Green => "green",
    Tint::Teal => "teal",
    Tint::Blue => "blue",
    Tint::Indigo => "indigo",
    Tint::Lavender => "lavender",
    Tint::Plum => "plum"
});

/// A model of an agent and how much it thinks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AgentModel {
    /// Model of that agent.
    pub model: ModelId,
    /// How much it thinks. `None` leaves it to the provider.
    pub effort: Option<Effort>,
}

/// What the user can choose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Notify when a session finishes or needs approval, and about new issues
    /// and pull requests.
    pub notifications: bool,
    /// Look for new issues and pull requests every minute.
    pub github_check: bool,
    /// Let the agent of a new session write its title.
    pub generate_titles: bool,
    /// Editor to open projects in, if one was chosen.
    pub editor: Option<String>,
    /// Colors of the interface.
    pub theme: Theme,
    /// Color that tints the interface.
    pub tint: Tint,
    /// How much of that color it gets, as a percentage of the designed amount.
    pub tint_strength: u8,
    /// Typeface of the interface text.
    pub interface_font: InterfaceFont,
    /// Typeface of code and the terminal.
    pub code_font: CodeFont,
    /// Typeface of headings.
    pub heading_font: HeadingFont,
    /// Size of the interface text.
    pub font_size: FontSize,
    /// Colors of the contribution heatmap.
    pub heatmap_palette: HeatmapPalette,
    /// Chosen language. `None` follows the system.
    pub locale: Option<Locale>,
    /// Provider of `session_model`.
    pub session_provider: Option<ProviderId>,
    /// Model new sessions start with, if one was chosen.
    pub session_model: Option<ModelId>,
    /// Permission mode new sessions start with.
    pub session_permission_mode: PermissionMode,
    /// Effort new sessions of `session_provider` start with. `None` leaves
    /// it to the provider.
    pub session_effort: Option<Effort>,
    /// Agents not offered for new sessions. The sessions they already have
    /// stay and can go on.
    pub disabled_agents: Vec<ProviderId>,
    /// What each agent uses when it helps in another agent's session. One not
    /// listed was never chosen.
    pub agent_models: BTreeMap<ProviderId, AgentModel>,
    /// Speech model dictation uses.
    pub dictation_model: DictationModel,
    /// Language dictation listens for, if its model lets it be chosen.
    pub dictation_language: DictationLanguage,
    /// Onboarding was completed, so it is not shown again.
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notifications: true,
            github_check: true,
            generate_titles: true,
            editor: None,
            theme: Theme::default(),
            tint: Tint::default(),
            tint_strength: 100,
            interface_font: InterfaceFont::default(),
            code_font: CodeFont::default(),
            heading_font: HeadingFont::default(),
            font_size: FontSize::default(),
            heatmap_palette: HeatmapPalette::default(),
            locale: None,
            session_provider: None,
            session_model: None,
            session_permission_mode: PermissionMode::Ask,
            session_effort: None,
            disabled_agents: Vec::new(),
            agent_models: BTreeMap::new(),
            dictation_model: DictationModel::default(),
            dictation_language: DictationLanguage::default(),
            onboarded: false,
        }
    }
}

/// The provider, model, permission mode and effort a new session starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionChoice {
    /// Agent that runs the session.
    pub provider: ProviderId,
    /// Model of that provider.
    pub model: ModelId,
    /// How tool calls are approved.
    pub permission_mode: PermissionMode,
    /// How much the agent thinks. `None` leaves it to the provider.
    pub effort: Option<Effort>,
}

impl Settings {
    /// Completes what the user chose for a new session with the saved
    /// defaults. The default model is only used with its own provider, since
    /// model ids mean nothing to another one; so is the default effort, whose
    /// levels differ between providers. `None` when no model is known.
    pub fn session_choice(
        &self,
        provider: Option<ProviderId>,
        model: Option<ModelId>,
        permission_mode: Option<PermissionMode>,
        effort: Option<Effort>,
    ) -> Option<SessionChoice> {
        let provider = provider.or_else(|| self.session_provider.clone())?;
        let saved = self.session_provider.as_ref() == Some(&provider);
        let model = model.or_else(|| saved.then(|| self.session_model.clone()).flatten())?;
        Some(SessionChoice {
            provider,
            model,
            permission_mode: permission_mode.unwrap_or(self.session_permission_mode),
            effort: effort.or_else(|| saved.then_some(self.session_effort).flatten()),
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
                            session_provider, session_model, session_permission_mode, onboarded,
                            session_effort, dictation_language,
                            interface_font, code_font, font_size, heatmap_palette,
                            heading_font, tint, tint_strength, disabled_agents,
                            dictation_model, generate_titles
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
                            session_effort: row
                                .get::<_, Option<String>>(9)?
                                .map(|text| effort_from_text(&text))
                                .transpose()?,
                            dictation_language: language_from_text(&row.get::<_, String>(10)?)?,
                            interface_font: row.get(11)?,
                            code_font: row.get(12)?,
                            font_size: row.get(13)?,
                            heatmap_palette: row.get(14)?,
                            heading_font: row.get(15)?,
                            tint: row.get(16)?,
                            tint_strength: row.get(17)?,
                            disabled_agents: agents_from_text(&row.get::<_, String>(18)?),
                            dictation_model: dictation_model_from_text(&row.get::<_, String>(19)?)?,
                            generate_titles: row.get(20)?,
                            agent_models: BTreeMap::new(),
                        })
                    },
                )
                .optional()?;
            let mut settings = saved.unwrap_or_default();
            settings.agent_models = connection
                .prepare("SELECT provider, model, effort FROM agent_models")?
                .query_map([], model_from_row)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(settings)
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
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT OR REPLACE INTO settings
                     (id, notifications, github_check, editor, theme, locale,
                      session_provider, session_model, session_permission_mode, onboarded,
                      session_effort, dictation_language,
                      interface_font, code_font, font_size, heatmap_palette,
                      heading_font, tint, tint_strength, disabled_agents, dictation_model,
                      generate_titles)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                         ?17, ?18, ?19, ?20, ?21)",
                params![
                    settings.notifications,
                    settings.github_check,
                    settings.editor,
                    settings.theme,
                    settings.locale,
                    settings.session_provider.as_ref().map(ProviderId::as_str),
                    settings.session_model.as_ref().map(ModelId::as_str),
                    mode_text(settings.session_permission_mode),
                    settings.onboarded,
                    settings.session_effort.map(effort_text),
                    language_text(settings.dictation_language),
                    settings.interface_font,
                    settings.code_font,
                    settings.font_size,
                    settings.heatmap_palette,
                    settings.heading_font,
                    settings.tint,
                    settings.tint_strength,
                    agents_text(&settings.disabled_agents),
                    dictation_model_text(settings.dictation_model),
                    settings.generate_titles
                ],
            )?;
            transaction.execute("DELETE FROM agent_models", [])?;
            for (provider, chosen) in &settings.agent_models {
                transaction.execute(
                    "INSERT INTO agent_models (provider, model, effort) VALUES (?1, ?2, ?3)",
                    params![
                        provider.as_str(),
                        chosen.model.as_str(),
                        chosen.effort.map(effort_text)
                    ],
                )?;
            }
            transaction.commit()?;
            Ok(())
        })
        .await
    }
}

/// Reads a provider, its model and its effort, in that order.
pub(crate) fn model_from_row(row: &Row<'_>) -> rusqlite::Result<(ProviderId, AgentModel)> {
    let effort = row.get::<_, Option<String>>(2)?;
    Ok((
        ProviderId::new(row.get::<_, String>(0)?),
        AgentModel {
            model: ModelId::new(row.get::<_, String>(1)?),
            effort: effort.map(|text| effort_from_text(&text)).transpose()?,
        },
    ))
}

/// Provider ids are Kira's own short words, so a comma separates them.
pub(crate) fn agents_text(agents: &[ProviderId]) -> String {
    let ids: Vec<_> = agents.iter().map(ProviderId::as_str).collect();
    ids.join(",")
}

pub(crate) fn agents_from_text(text: &str) -> Vec<ProviderId> {
    text.split(',')
        .filter(|id| !id.is_empty())
        .map(ProviderId::new)
        .collect()
}

fn language_text(language: DictationLanguage) -> &'static str {
    match language {
        DictationLanguage::English => "english",
        DictationLanguage::Spanish => "spanish",
        DictationLanguage::Auto => "auto",
    }
}

fn language_from_text(text: &str) -> rusqlite::Result<DictationLanguage> {
    match text {
        "english" => Ok(DictationLanguage::English),
        "spanish" => Ok(DictationLanguage::Spanish),
        "auto" => Ok(DictationLanguage::Auto),
        other => Err(unknown_value("dictation language", other)),
    }
}

fn dictation_model_text(model: DictationModel) -> &'static str {
    match model {
        DictationModel::Parakeet => "parakeet",
        DictationModel::Whisper => "whisper",
    }
}

fn dictation_model_from_text(text: &str) -> rusqlite::Result<DictationModel> {
    match text {
        "parakeet" => Ok(DictationModel::Parakeet),
        "whisper" => Ok(DictationModel::Whisper),
        other => Err(unknown_value("dictation model", other)),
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
            session_effort: Some(Effort::High),
            ..Settings::default()
        };

        let defaults = settings.session_choice(None, None, None, None);
        assert_eq!(
            defaults,
            Some(SessionChoice {
                provider: claude.clone(),
                model: ModelId::new("opus"),
                permission_mode: PermissionMode::Plan,
                effort: Some(Effort::High),
            })
        );

        let chosen = settings.session_choice(
            Some(claude),
            Some(ModelId::new("sonnet")),
            Some(PermissionMode::Ask),
            Some(Effort::Low),
        );
        assert_eq!(
            chosen.map(|choice| (choice.model, choice.effort)),
            Some((ModelId::new("sonnet"), Some(Effort::Low)))
        );

        // Another provider's model is never assumed.
        assert_eq!(
            settings.session_choice(Some(other.clone()), None, None, None),
            None
        );
        // Nor its effort, whose levels may not exist there.
        assert_eq!(
            settings
                .session_choice(Some(other), Some(ModelId::new("m")), None, None)
                .map(|choice| (choice.permission_mode, choice.effort)),
            Some((PermissionMode::Plan, None))
        );
        assert_eq!(
            Settings::default().session_choice(None, None, None, None),
            None
        );
    }

    #[tokio::test]
    async fn starts_with_defaults_and_keeps_the_latest_choice() {
        let storage = Storage::open_in_memory().await.expect("opens");
        assert_eq!(
            storage.settings().await.expect("reads"),
            Settings::default()
        );

        assert_eq!(
            Settings::default().dictation_language,
            DictationLanguage::English
        );

        let look = Settings::default();
        assert_eq!(
            (
                look.interface_font,
                look.code_font,
                look.heading_font,
                look.font_size,
                look.heatmap_palette
            ),
            (
                InterfaceFont::Manrope,
                CodeFont::CascadiaCode,
                HeadingFont::SpaceGrotesk,
                FontSize::Medium,
                HeatmapPalette::Green
            )
        );

        assert_eq!((look.tint, look.tint_strength), (Tint::Neutral, 100));

        for (editor, theme, locale, model, mode, effort, language, disabled) in [
            (
                "zed",
                Theme::Light,
                Some(Locale::Es),
                Some("opus"),
                PermissionMode::Plan,
                Some(Effort::XHigh),
                DictationLanguage::Spanish,
                &["claude", "codex"][..],
            ),
            (
                "cursor",
                Theme::Dark,
                None,
                None,
                PermissionMode::Ask,
                None,
                DictationLanguage::Auto,
                &[],
            ),
            (
                "vscode",
                Theme::System,
                Some(Locale::En),
                Some("sonnet"),
                PermissionMode::AcceptEdits,
                Some(Effort::Low),
                DictationLanguage::English,
                &["codex"],
            ),
        ] {
            let chosen = Settings {
                notifications: false,
                github_check: false,
                generate_titles: false,
                editor: Some(editor.into()),
                theme,
                locale,
                session_provider: model.map(|_| ProviderId::new("claude")),
                session_model: model.map(ModelId::new),
                session_permission_mode: mode,
                session_effort: effort,
                disabled_agents: disabled.iter().copied().map(ProviderId::new).collect(),
                // Fewer than before in the second round, so a removed one does not stay.
                agent_models: disabled
                    .iter()
                    .map(|id| {
                        let model = ModelId::new(format!("{id}-{editor}"));
                        (ProviderId::new(*id), AgentModel { model, effort })
                    })
                    .collect(),
                dictation_language: language,
                dictation_model: DictationModel::Whisper,
                // Every choice differs from the default, so none is lost on the way.
                interface_font: InterfaceFont::Geist,
                code_font: CodeFont::JetBrainsMono,
                heading_font: HeadingFont::Inter,
                font_size: FontSize::ExtraLarge,
                heatmap_palette: HeatmapPalette::Purple,
                tint: Tint::Lavender,
                tint_strength: 160,
                onboarded: true,
            };
            storage.save_settings(chosen.clone()).await.expect("saves");
            assert_eq!(storage.settings().await.expect("reads"), chosen);
        }
    }
}
