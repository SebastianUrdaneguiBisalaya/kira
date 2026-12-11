//! What can go wrong while dictating.

use std::io;

/// A failure of the model download or of dictation.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Dictation was started before downloading the model.
    #[error("the speech model is not downloaded")]
    ModelMissing,
    /// The downloaded file is not the expected model.
    #[error("the downloaded model is damaged, download it again")]
    ModelDamaged,
    /// The model could not be downloaded.
    #[error("could not download the speech model: {0}")]
    Download(String),
    /// There is no microphone.
    #[error("no microphone was found")]
    NoMicrophone,
    /// The microphone could not be used, often because the system denied it.
    #[error("could not use the microphone: {0}")]
    Microphone(String),
    /// The speech engine failed.
    #[error("could not transcribe: {0}")]
    Transcription(String),
    /// Reading or writing the model file failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}
