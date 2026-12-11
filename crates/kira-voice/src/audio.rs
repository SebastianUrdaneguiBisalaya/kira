//! The microphone, delivered as the mono 16 kHz audio the model expects.

use std::sync::mpsc::SyncSender;

use cpal::{
    ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::Error;

/// Samples per second the model expects.
pub(crate) const SAMPLE_RATE: u32 = 16_000;

/// What the microphone sends.
pub(crate) enum Input {
    Audio(Vec<f32>),
    Failed(String),
}

/// Starts recording from the default microphone. Dropping the stream stops it.
///
/// Audio is dropped if the receiver falls so far behind that the channel fills:
/// better than growing without limit or blocking the audio thread.
pub(crate) fn record(sender: SyncSender<Input>) -> Result<Stream, Error> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or(Error::NoMicrophone)?;
    let supported = device.default_input_config().map_err(microphone)?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, sender),
        SampleFormat::I16 => build::<i16>(&device, config, sender),
        SampleFormat::I32 => build::<i32>(&device, config, sender),
        SampleFormat::U16 => build::<u16>(&device, config, sender),
        other => Err(Error::Microphone(format!("unsupported format {other}"))),
    }?;
    stream.play().map_err(microphone)?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    sender: SyncSender<Input>,
) -> Result<Stream, Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let mut resampler = Resampler::new(config.sample_rate);
    let errors = sender.clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &_| {
                let mut audio = Vec::new();
                for frame in data.chunks_exact(channels) {
                    let sum: f32 = frame.iter().map(|&s| f32::from_sample(s)).sum();
                    resampler.push(sum / channels as f32, &mut audio);
                }
                let _ = sender.try_send(Input::Audio(audio));
            },
            move |error: cpal::Error| {
                // These interrupt nothing.
                if !matches!(
                    error.kind(),
                    ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
                ) {
                    let _ = errors.try_send(Input::Failed(error.to_string()));
                }
            },
            None,
        )
        .map_err(microphone)
}

fn microphone(error: cpal::Error) -> Error {
    Error::Microphone(error.to_string())
}

/// Converts any rate to [`SAMPLE_RATE`] by averaging, which is enough for
/// speech and avoids a signal processing dependency.
struct Resampler {
    rate: u32,
    phase: u32,
    sum: f32,
    count: u32,
}

impl Resampler {
    fn new(rate: u32) -> Self {
        Self {
            rate: rate.max(1),
            phase: 0,
            sum: 0.0,
            count: 0,
        }
    }

    fn push(&mut self, sample: f32, out: &mut Vec<f32>) {
        self.sum += sample;
        self.count += 1;
        self.phase += SAMPLE_RATE;
        if self.phase < self.rate {
            return;
        }
        let average = self.sum / self.count as f32;
        // More than once when the microphone is slower than the model.
        while self.phase >= self.rate {
            self.phase -= self.rate;
            out.push(average);
        }
        self.sum = 0.0;
        self.count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_stays_one_second() {
        for rate in [8_000, 16_000, 44_100, 48_000] {
            let mut resampler = Resampler::new(rate);
            let mut out = Vec::new();
            for _ in 0..rate {
                resampler.push(0.5, &mut out);
            }
            assert_eq!(out.len(), SAMPLE_RATE as usize, "from {rate} Hz");
            assert!(out.iter().all(|&s| (s - 0.5).abs() < 1e-6));
        }
    }
}
