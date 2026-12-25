//! The speech model dictation uses and the language it listens for, shared by
//! the saved settings and the speech engine.

use serde::{Deserialize, Serialize};

/// The language being spoken, for the models that let it be chosen. Choosing one is more reliable than detecting
/// it: detection works per phrase and often fails on short ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum DictationLanguage {
    /// English.
    #[default]
    English,
    /// Spanish.
    Spanish,
    /// Detected from the audio of each phrase.
    Auto,
}

/// A speech model the user can download.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum DictationModel {
    /// Parakeet TDT 0.6B v3: fast on any computer. Understands 25 European
    /// languages and always detects which one is spoken.
    #[default]
    Parakeet,
    /// Whisper large-v3-turbo: about 100 languages, which can be chosen. Slow
    /// without a GPU.
    Whisper,
}
