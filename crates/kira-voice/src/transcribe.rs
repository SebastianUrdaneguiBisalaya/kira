//! The speech model and the voice detector, held in memory only while they live.

use std::path::Path;

use transcribe_cpp::{Model, ModelOptions, RunOptions, Session, SessionOptions, VadSession};

use kira_core::{DictationLanguage, DictationModel};

use crate::{Error, audio::SAMPLE_RATE, dictation::Speech, model::ModelFiles};

/// Shorter phrases are padded with silence: a second is enough context to
/// recognize a single word, and Whisper ignores anything shorter.
const MIN_SAMPLES: usize = SAMPLE_RATE as usize * 11 / 10;

/// Finds the voice in the audio and turns it into text.
pub(crate) struct Transcriber {
    session: Session,
    detector: VadSession,
    options: RunOptions,
}

impl Transcriber {
    pub(crate) fn load(
        files: &ModelFiles,
        model: DictationModel,
        language: DictationLanguage,
    ) -> Result<Self, Error> {
        // Keeps the engine from printing to the terminal.
        transcribe_cpp::disable_logging();
        let cores = std::thread::available_parallelism().map_or(4, usize::from);
        let session = load(&files.speech)?
            .session_with(&SessionOptions {
                // Leaves cores for the agents running alongside.
                n_threads: (cores / 2).clamp(1, 8) as i32,
                ..SessionOptions::default()
            })
            .map_err(failed)?;
        let detector = load(&files.detector)?.vad_session().map_err(failed)?;
        Ok(Self {
            session,
            detector,
            options: RunOptions {
                language: code(model, language).map(Into::into),
                ..RunOptions::default()
            },
        })
    }
}

impl Speech for Transcriber {
    fn voice(&mut self, frame: &[f32]) -> Result<f32, Error> {
        let result = self.detector.stream_feed(frame).map_err(failed)?;
        Ok(result.probs.last().copied().unwrap_or(0.0))
    }

    fn transcribe(&mut self, mut audio: Vec<f32>) -> Result<String, Error> {
        audio.resize(audio.len().max(MIN_SAMPLES), 0.0);
        let transcript = self.session.run(&audio, &self.options).map_err(failed)?;
        Ok(spoken(&transcript.text).to_owned())
    }
}

fn load(path: &Path) -> Result<Model, Error> {
    let options = ModelOptions {
        // Windows cannot delete a mapped file, so deleting the model right
        // after dictating would fail.
        no_mmap: cfg!(windows),
        ..ModelOptions::default()
    };
    Model::load_with(path, &options).map_err(failed)
}

/// The code the model knows the language by, or `None` to detect it.
fn code(model: DictationModel, language: DictationLanguage) -> Option<&'static str> {
    match (model, language) {
        (DictationModel::Parakeet, _) | (_, DictationLanguage::Auto) => None,
        (DictationModel::Whisper, DictationLanguage::English) => Some("en"),
        (DictationModel::Whisper, DictationLanguage::Spanish) => Some("es"),
    }
}

/// Drops the descriptions of sounds Whisper writes, such as `[BLANK_AUDIO]` or
/// `(music)`.
fn spoken(text: &str) -> &str {
    let text = text.trim();
    let described = (text.starts_with('[') && text.ends_with(']'))
        || (text.starts_with('(') && text.ends_with(')'));
    if described { "" } else { text }
}

fn failed(error: transcribe_cpp::Error) -> Error {
    Error::Transcription(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_descriptions_are_not_text() {
        assert_eq!(spoken(" [BLANK_AUDIO] "), "");
        assert_eq!(spoken("(music)"), "");
        assert_eq!(
            spoken(" Fix the bug (the second one). "),
            "Fix the bug (the second one)."
        );
    }
}
