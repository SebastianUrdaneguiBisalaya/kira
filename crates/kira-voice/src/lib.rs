//! Local dictation: records the microphone and transcribes it on this machine.
//!
//! Audio never leaves the computer. The only network access is downloading the
//! speech model, and only when asked to.
#![warn(missing_docs)]

mod audio;
mod dictation;
mod error;
mod model;
mod segment;
mod transcribe;

pub use dictation::{Dictation, DictationEvent};
pub use error::Error;
pub use kira_core::{DictationLanguage, DictationModel};
pub use model::{ModelProgress, ModelStatus, ModelStore};
