//! The speech model, held in memory only while this value lives.

use std::path::Path;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use kira_core::DictationLanguage;

use crate::{Error, audio::SAMPLE_RATE};

/// The model ignores anything shorter than a second.
const MIN_SAMPLES: usize = SAMPLE_RATE as usize * 11 / 10;
/// Above this the model itself doubts anyone spoke.
const NO_SPEECH: f32 = 0.6;

pub(crate) struct Transcriber {
    state: whisper_rs::WhisperState,
    threads: i32,
}

impl Transcriber {
    pub(crate) fn load(model: &Path) -> Result<Self, Error> {
        // Keeps the engine from printing to the terminal.
        whisper_rs::install_logging_hooks();
        let context = WhisperContext::new_with_params(model, WhisperContextParameters::default())
            .map_err(failed)?;
        let cores = std::thread::available_parallelism().map_or(4, usize::from);
        Ok(Self {
            state: context.create_state().map_err(failed)?,
            // Leaves cores for the agents running alongside.
            threads: (cores / 2).clamp(1, 8) as i32,
        })
    }

    /// The text of a phrase, empty if it held no speech.
    pub(crate) fn transcribe(
        &mut self,
        mut audio: Vec<f32>,
        language: DictationLanguage,
    ) -> Result<String, Error> {
        audio.resize(audio.len().max(MIN_SAMPLES), 0.0);
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(code(language)));
        params.set_n_threads(self.threads);
        params.set_no_context(true);
        params.set_suppress_nst(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        self.state.full(params, &audio).map_err(failed)?;

        let mut text = String::new();
        for segment in self.state.as_iter() {
            if segment.no_speech_probability() < NO_SPEECH {
                text.push_str(&segment.to_str_lossy().map_err(failed)?);
            }
        }
        Ok(spoken(&text).to_owned())
    }
}

/// The code the model knows the language by.
fn code(language: DictationLanguage) -> &'static str {
    match language {
        DictationLanguage::English => "en",
        DictationLanguage::Spanish => "es",
        DictationLanguage::Auto => "auto",
    }
}

/// Drops descriptions of sounds, such as `[BLANK_AUDIO]` or `(music)`.
fn spoken(text: &str) -> &str {
    let text = text.trim();
    let described = (text.starts_with('[') && text.ends_with(']'))
        || (text.starts_with('(') && text.ends_with(')'));
    if described { "" } else { text }
}

fn failed(error: whisper_rs::WhisperError) -> Error {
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
