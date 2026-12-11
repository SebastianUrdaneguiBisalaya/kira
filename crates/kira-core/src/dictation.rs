//! The language dictation listens for, shared by the saved settings and the
//! speech model.

use serde::{Deserialize, Serialize};

/// The language being spoken. Choosing one is more reliable than detecting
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
