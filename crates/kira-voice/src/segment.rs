//! Splits a stream of audio into phrases at the pauses, so text appears while
//! the user is still speaking.

use std::collections::VecDeque;

use crate::audio::SAMPLE_RATE;

const SECOND: usize = SAMPLE_RATE as usize;
/// 30 ms, the window loudness is measured over.
const FRAME: usize = SECOND * 30 / 1000;
/// Silence that ends a phrase.
const PAUSE_FRAMES: usize = 700 / 30;
/// Shorter sounds are clicks or coughs.
const MIN_VOICED_FRAMES: usize = 250 / 30;
/// Audio kept from before the voice starts, so first syllables are not cut.
const LEAD: usize = SECOND * 300 / 1000;
/// Longest phrase. It bounds memory when there are no pauses; the model reads
/// at most 30 seconds at once.
const MAX_PHRASE: usize = SECOND * 25;
/// Quietest level that can count as voice.
const MIN_THRESHOLD: f32 = 0.008;
const MAX_THRESHOLD: f32 = 0.1;

/// Collects audio and hands back each phrase once it ends.
pub(crate) struct Segmenter {
    /// Samples not yet forming a whole frame.
    pending: Vec<f32>,
    lead: VecDeque<f32>,
    phrase: Vec<f32>,
    voiced: usize,
    quiet: usize,
    /// Loudness of the room, learned from the silences.
    noise: f32,
}

impl Segmenter {
    pub(crate) fn new() -> Self {
        Self {
            pending: Vec::with_capacity(FRAME),
            lead: VecDeque::with_capacity(LEAD + FRAME),
            phrase: Vec::new(),
            voiced: 0,
            quiet: 0,
            noise: 0.003,
        }
    }

    /// Adds audio, appending to `phrases` those that ended.
    pub(crate) fn push(&mut self, mut audio: &[f32], phrases: &mut Vec<Vec<f32>>) {
        while !audio.is_empty() {
            let take = (FRAME - self.pending.len()).min(audio.len());
            self.pending.extend_from_slice(&audio[..take]);
            audio = &audio[take..];
            if self.pending.len() == FRAME {
                self.frame(phrases);
                self.pending.clear();
            }
        }
    }

    /// The phrase being spoken, when recording stops.
    pub(crate) fn finish(&mut self) -> Option<Vec<f32>> {
        self.pending.clear();
        self.end()
    }

    fn frame(&mut self, phrases: &mut Vec<Vec<f32>>) {
        let energy: f32 = self.pending.iter().map(|s| s * s).sum();
        let level = (energy / FRAME as f32).sqrt();
        let voice = level > (self.noise * 3.0).clamp(MIN_THRESHOLD, MAX_THRESHOLD);
        if !voice {
            self.noise = self.noise * 0.95 + level * 0.05;
        }

        if self.phrase.is_empty() {
            if !voice {
                self.lead.extend(&self.pending);
                let excess = self.lead.len().saturating_sub(LEAD);
                self.lead.drain(..excess);
                return;
            }
            self.phrase.extend(self.lead.drain(..));
        }
        self.phrase.extend_from_slice(&self.pending);
        if voice {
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

    fn split(parts: &[Vec<f32>]) -> (Vec<Vec<f32>>, Option<Vec<f32>>) {
        let mut segmenter = Segmenter::new();
        let mut phrases = Vec::new();
        // In uneven pieces, like a real microphone.
        for chunk in parts.concat().chunks(171) {
            segmenter.push(chunk, &mut phrases);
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
    fn speech_without_pauses_is_still_bounded() {
        let (phrases, rest) = split(&[tone(60.0)]);
        assert_eq!(phrases.len(), 2);
        assert!(phrases.iter().all(|p| p.len() <= MAX_PHRASE + FRAME));
        assert!(rest.is_some());
    }
}
