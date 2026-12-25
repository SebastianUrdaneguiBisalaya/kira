//! Splits a stream of audio into phrases at the pauses, so text appears while
//! the user is still speaking.

use std::collections::VecDeque;

use crate::{Error, audio::SAMPLE_RATE};

const SECOND: usize = SAMPLE_RATE as usize;
/// 32 ms, the window the voice detector judges at once.
pub(crate) const FRAME: usize = 512;
/// Silence that ends a phrase.
const PAUSE_FRAMES: usize = SECOND * 700 / 1000 / FRAME;
/// Shorter sounds are clicks or coughs.
const MIN_VOICED_FRAMES: usize = SECOND * 250 / 1000 / FRAME;
/// Audio kept from before the voice starts, so first syllables are not cut.
const LEAD: usize = SECOND * 300 / 1000;
/// Longest phrase. It bounds memory and the wait for the text when there are
/// no pauses.
const MAX_PHRASE: usize = SECOND * 25;
/// How likely voice must be to start counting.
const VOICE: f32 = 0.5;
/// How likely it must stay. Lower, so soft endings are not cut.
const STILL_VOICE: f32 = 0.35;

/// Collects audio and hands back each phrase once it ends.
pub(crate) struct Segmenter {
    /// Samples not yet forming a whole frame.
    pending: Vec<f32>,
    lead: VecDeque<f32>,
    phrase: Vec<f32>,
    voiced: usize,
    quiet: usize,
    speaking: bool,
}

impl Segmenter {
    pub(crate) fn new() -> Self {
        Self {
            pending: Vec::with_capacity(FRAME),
            lead: VecDeque::with_capacity(LEAD + FRAME),
            phrase: Vec::new(),
            voiced: 0,
            quiet: 0,
            speaking: false,
        }
    }

    /// Adds audio, appending to `phrases` those that ended. `voice` tells how
    /// likely a frame is to hold voice, from 0 to 1.
    ///
    /// # Errors
    ///
    /// Fails if `voice` does.
    pub(crate) fn push(
        &mut self,
        mut audio: &[f32],
        mut voice: impl FnMut(&[f32]) -> Result<f32, Error>,
        phrases: &mut Vec<Vec<f32>>,
    ) -> Result<(), Error> {
        while !audio.is_empty() {
            let take = (FRAME - self.pending.len()).min(audio.len());
            self.pending.extend_from_slice(&audio[..take]);
            audio = &audio[take..];
            if self.pending.len() == FRAME {
                let likelihood = voice(&self.pending)?;
                self.frame(likelihood, phrases);
                self.pending.clear();
            }
        }
        Ok(())
    }

    /// The phrase being spoken, when recording stops.
    pub(crate) fn finish(&mut self) -> Option<Vec<f32>> {
        // Less than a frame, but it may be the end of the last word.
        if !self.phrase.is_empty() {
            self.phrase.extend_from_slice(&self.pending);
        }
        self.pending.clear();
        self.end()
    }

    fn frame(&mut self, likelihood: f32, phrases: &mut Vec<Vec<f32>>) {
        self.speaking = likelihood >= if self.speaking { STILL_VOICE } else { VOICE };

        if self.phrase.is_empty() {
            if !self.speaking {
                self.lead.extend(&self.pending);
                let excess = self.lead.len().saturating_sub(LEAD);
                self.lead.drain(..excess);
                return;
            }
            self.phrase.extend(self.lead.drain(..));
        }
        self.phrase.extend_from_slice(&self.pending);
        if self.speaking {
            self.voiced += 1;
            self.quiet = 0;
        } else {
            self.quiet += 1;
        }
        if self.quiet >= PAUSE_FRAMES || self.phrase.len() >= MAX_PHRASE {
            phrases.extend(self.end());
        }
    }

    fn end(&mut self) -> Option<Vec<f32>> {
        let phrase = std::mem::take(&mut self.phrase);
        let voiced = std::mem::take(&mut self.voiced);
        self.quiet = 0;
        (voiced >= MIN_VOICED_FRAMES).then_some(phrase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f32) -> Vec<f32> {
        (0..(SECOND as f32 * seconds) as usize)
            .map(|i| if i % 40 < 20 { 0.2 } else { -0.2 })
            .collect()
    }

    fn silence(seconds: f32) -> Vec<f32> {
        vec![0.0; (SECOND as f32 * seconds) as usize]
    }

    /// Stands in for the detector: any sound is voice.
    fn loud(frame: &[f32]) -> f32 {
        if frame.iter().any(|s| s.abs() > 0.1) {
            1.0
        } else {
            0.0
        }
    }

    fn split(parts: &[Vec<f32>]) -> (Vec<Vec<f32>>, Option<Vec<f32>>) {
        let mut segmenter = Segmenter::new();
        let mut phrases = Vec::new();
        // In uneven pieces, like a real microphone.
        for chunk in parts.concat().chunks(171) {
            segmenter
                .push(chunk, |frame| Ok(loud(frame)), &mut phrases)
                .expect("detects");
        }
        (phrases, segmenter.finish())
    }

    #[test]
    fn a_pause_ends_a_phrase() {
        let (phrases, rest) = split(&[silence(1.0), tone(1.0), silence(1.0), tone(0.5)]);
        assert_eq!(phrases.len(), 1);
        // The voice, plus a little silence around it.
        assert!(phrases[0].len() > SECOND && phrases[0].len() < SECOND * 22 / 10);
        assert!(rest.is_some());
    }

    #[test]
    fn silence_and_clicks_are_ignored() {
        let (phrases, rest) = split(&[silence(2.0), tone(0.06), silence(2.0)]);
        assert!(phrases.is_empty());
        assert!(rest.is_none());
    }

    #[test]
    fn a_soft_ending_stays_in_the_phrase() {
        let mut segmenter = Segmenter::new();
        let mut phrases = Vec::new();
        let mut hear = |likelihood: f32, frames: usize| {
            for _ in 0..frames {
                segmenter
                    .push(&[0.0; FRAME], |_| Ok(likelihood), &mut phrases)
                    .expect("detects");
            }
        };
        hear(0.4, 40);
        hear(0.9, 10);
        hear(0.4, 40);
        // Still the same phrase: unsure frames end none, and start none.
        assert_eq!(segmenter.phrase.len(), LEAD + FRAME * 50);
        assert!(phrases.is_empty());
    }

    #[test]
    fn speech_without_pauses_is_still_bounded() {
        let (phrases, rest) = split(&[tone(60.0)]);
        assert_eq!(phrases.len(), 2);
        assert!(phrases.iter().all(|p| p.len() <= MAX_PHRASE + FRAME));
        assert!(rest.is_some());
    }
}
