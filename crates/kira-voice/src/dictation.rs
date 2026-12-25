//! One dictation: a thread that records, splits and transcribes until stopped.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
    time::Duration,
};

use serde::Serialize;
use ts_rs::TS;

use kira_core::{DictationLanguage, DictationModel};

use crate::{
    Error, ModelStore,
    audio::{self, Input},
    segment::Segmenter,
    transcribe::Transcriber,
};

/// Audio chunks that may wait while a phrase is transcribed, roughly 40
/// seconds of speech.
const BACKLOG: usize = 4096;
/// How often a quiet microphone checks whether to stop.
const TICK: Duration = Duration::from_millis(100);

const RECORDING: u8 = 0;
const STOPPING: u8 = 1;
const CANCELLED: u8 = 2;

/// What happens during a dictation.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DictationEvent {
    /// A phrase was understood.
    Phrase {
        /// Its text, to be added to what was already written.
        text: String,
    },
    /// Dictation cannot continue.
    Failed {
        /// Why.
        message: String,
    },
    /// Always the last event: the microphone and the model are released.
    Finished,
}

/// A running dictation. Dropping it cancels it.
#[derive(Debug)]
pub struct Dictation {
    state: Arc<AtomicU8>,
}

impl Dictation {
    /// Opens the microphone and starts transcribing, reporting to `on_event`
    /// from another thread. Speech is captured while the model loads.
    ///
    /// `language` only matters to a model that lets it be chosen.
    ///
    /// Blocks until the microphone is open.
    ///
    /// # Errors
    ///
    /// Fails if the model is not downloaded or the microphone cannot be used.
    pub fn start(
        models: &ModelStore,
        model: DictationModel,
        language: DictationLanguage,
        on_event: impl FnMut(DictationEvent) + Send + 'static,
    ) -> Result<Self, Error> {
        let files = models.installed(model).ok_or(Error::ModelMissing)?;
        Self::spawn(
            audio::record,
            move || Transcriber::load(&files, model, language),
            on_event,
        )
    }

    /// Runs a dictation with any microphone and model, so tests can check that
    /// both are released without real hardware or a download.
    fn spawn<M, S: Speech>(
        open_microphone: impl FnOnce(SyncSender<Input>) -> Result<M, Error> + Send + 'static,
        load_model: impl FnOnce() -> Result<S, Error> + Send + 'static,
        mut on_event: impl FnMut(DictationEvent) + Send + 'static,
    ) -> Result<Self, Error> {
        let state = Arc::new(AtomicU8::new(RECORDING));
        let (opened, wait_open) = mpsc::sync_channel(1);
        let shared = Arc::clone(&state);
        // The thread owns the microphone: its stream cannot move between threads.
        thread::Builder::new()
            .name("dictation".into())
            .spawn(move || {
                let (sender, input) = mpsc::sync_channel(BACKLOG);
                let microphone = match open_microphone(sender) {
                    Ok(microphone) => microphone,
                    Err(error) => {
                        let _ = opened.send(Err(error));
                        return;
                    }
                };
                let _ = opened.send(Ok(()));
                // The model is local to `listen`, so it is freed on return.
                let result = load_model()
                    .and_then(|model| listen(model, microphone, &input, &shared, &mut on_event));
                if let Err(error) = result {
                    on_event(DictationEvent::Failed {
                        message: error.to_string(),
                    });
                }
                on_event(DictationEvent::Finished);
            })?;
        wait_open
            .recv()
            .map_err(|_| Error::Microphone("recording stopped unexpectedly".into()))??;
        Ok(Self { state })
    }

    /// Closes the microphone. What was already said is still transcribed.
    pub fn stop(&self) {
        let _ =
            self.state
                .compare_exchange(RECORDING, STOPPING, Ordering::Relaxed, Ordering::Relaxed);
    }
}

impl Drop for Dictation {
    fn drop(&mut self) {
        self.state.store(CANCELLED, Ordering::Relaxed);
    }
}

/// What finds voice in the audio and turns it into text.
pub(crate) trait Speech {
    /// How likely the next [`FRAME`](crate::segment::FRAME) samples are to hold
    /// voice, from 0 to 1.
    fn voice(&mut self, frame: &[f32]) -> Result<f32, Error>;

    /// The text of a phrase, empty if nothing was understood.
    fn transcribe(&mut self, audio: Vec<f32>) -> Result<String, Error>;
}

/// Transcribes until stopped. Owns the model and the microphone, so returning
/// for any reason releases both.
fn listen<M, S: Speech>(
    mut model: S,
    microphone: M,
    input: &Receiver<Input>,
    state: &AtomicU8,
    on_event: &mut impl FnMut(DictationEvent),
) -> Result<(), Error> {
    let mut segmenter = Segmenter::new();
    let mut phrases = Vec::new();
    let mut say = |model: &mut S, audio: Vec<f32>| -> Result<(), Error> {
        if state.load(Ordering::Relaxed) == CANCELLED {
            return Ok(());
        }
        let text = model.transcribe(audio)?;
        if !text.is_empty() {
            on_event(DictationEvent::Phrase { text });
        }
        Ok(())
    };

    while state.load(Ordering::Relaxed) == RECORDING {
        match input.recv_timeout(TICK) {
            Ok(Input::Audio(audio)) => {
                segmenter.push(&audio, |frame| model.voice(frame), &mut phrases)?;
            }
            Ok(Input::Failed(message)) => return Err(Error::Microphone(message)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        for phrase in phrases.drain(..) {
            say(&mut model, phrase)?;
        }
    }

    // Closes the microphone before transcribing what is left.
    drop(microphone);
    while let Ok(Input::Audio(audio)) = input.try_recv() {
        segmenter.push(&audio, |frame| model.voice(frame), &mut phrases)?;
    }
    phrases.extend(segmenter.finish());
    phrases
        .into_iter()
        .try_for_each(|phrase| say(&mut model, phrase))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// Counts the microphones and models that have not been released.
    struct Alive(Arc<AtomicUsize>);

    impl Alive {
        fn new(count: &Arc<AtomicUsize>) -> Self {
            count.fetch_add(1, Ordering::SeqCst);
            Self(Arc::clone(count))
        }
    }

    impl Drop for Alive {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    struct FakeModel {
        _alive: Alive,
        broken: bool,
    }

    impl Speech for FakeModel {
        fn voice(&mut self, _: &[f32]) -> Result<f32, Error> {
            Ok(1.0)
        }

        fn transcribe(&mut self, _: Vec<f32>) -> Result<String, Error> {
            if self.broken {
                return Err(Error::Transcription("broken".into()));
            }
            Ok("hello".into())
        }
    }

    /// A dictation that hears one second of voice.
    fn dictate(count: &Arc<AtomicUsize>, broken: bool) -> (Dictation, Receiver<DictationEvent>) {
        let (events, received) = mpsc::channel();
        let (microphone, model) = (Arc::clone(count), Arc::clone(count));
        let dictation = Dictation::spawn(
            move |sender| {
                let voice = (0..16_000)
                    .map(|i| if i % 40 < 20 { 0.2 } else { -0.2 })
                    .collect();
                let _ = sender.send(Input::Audio(voice));
                Ok((Alive::new(&microphone), sender))
            },
            move || {
                Ok(FakeModel {
                    _alive: Alive::new(&model),
                    broken,
                })
            },
            move |event| {
                let _ = events.send(event);
            },
        )
        .expect("starts");
        (dictation, received)
    }

    /// Every event up to the last one.
    fn until_finished(events: &Receiver<DictationEvent>) -> Vec<DictationEvent> {
        let mut all = Vec::new();
        loop {
            let event = events
                .recv_timeout(Duration::from_secs(5))
                .expect("the dictation ends");
            let last = matches!(event, DictationEvent::Finished);
            all.push(event);
            if last {
                return all;
            }
        }
    }

    #[test]
    fn stopping_keeps_the_text_and_releases_everything() {
        let count = Arc::default();
        let (dictation, events) = dictate(&count, false);
        dictation.stop();
        let events = until_finished(&events);
        assert!(matches!(&events[0], DictationEvent::Phrase { text } if text == "hello"));
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn cancelling_releases_everything() {
        let count = Arc::default();
        let (dictation, events) = dictate(&count, false);
        drop(dictation);
        until_finished(&events);
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_failure_releases_everything() {
        let count = Arc::default();
        let (dictation, events) = dictate(&count, true);
        dictation.stop();
        let events = until_finished(&events);
        assert!(matches!(events[0], DictationEvent::Failed { .. }));
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn many_dictations_leave_nothing_behind() {
        let count = Arc::default();
        for _ in 0..50 {
            let (dictation, events) = dictate(&count, false);
            dictation.stop();
            until_finished(&events);
        }
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }
}
