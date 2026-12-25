//! The speech model files: downloading, verifying and deleting them.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::{fs, io::AsyncWriteExt};
use ts_rs::TS;

use crate::Error;

/// Parakeet TDT 0.6B v3, which transcribes 25 European languages and detects
/// which one is spoken. Pinned to a revision, like every file here, so it never
/// changes under us.
const SPEECH: Source = Source {
    file: "parakeet-tdt-0.6b-v3-Q5_K_M.gguf",
    url: "https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/d8d8c32cb2017c57e5307767343e97870f8a7f53/parakeet-tdt-0.6b-v3-Q5_K_M.gguf",
    size: 548_946_272,
    sha256: "cc722e76adc1a629fc0b2535de879d99b8160d07ad4c0215e2ca7d7ea0ae4b8f",
};

/// Silero VAD v6.2, which tells voice from silence and noise.
const DETECTOR: Source = Source {
    file: "silero-vad-v6.2-F32.gguf",
    url: "https://huggingface.co/handy-computer/silero-vad-v6.2-gguf/resolve/a9b2d61c20ae4ddf3644edb34969e8185a485448/silero-vad-v6.2-F32.gguf",
    size: 1_241_056,
    sha256: "0d871a800c420fdd5d1b17a3aea4296d1c39608f0ff4a9295eb76457eb1c88e6",
};

/// Everything the user sees as one model.
const FILES: [Source; 2] = [SPEECH, DETECTOR];
const TOTAL: u64 = SPEECH.size + DETECTOR.size;

/// Whisper `base`, used up to Kira 0.1.8. Useless now, so it is removed.
const RETIRED: &str = "ggml-base.bin";

/// Where the downloaded files are.
pub(crate) struct ModelFiles {
    pub(crate) speech: PathBuf,
    pub(crate) detector: PathBuf,
}

#[derive(Clone, Copy)]
struct Source {
    file: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

/// Whether the model is on disk.
#[derive(Clone, Copy, Debug, Serialize, TS)]
pub struct ModelStatus {
    /// Ready to dictate.
    pub installed: bool,
    /// Size of the download in bytes.
    pub size: u64,
}

/// How much of the model has arrived.
#[derive(Clone, Copy, Debug, Serialize, TS)]
pub struct ModelProgress {
    /// Bytes received.
    pub downloaded: u64,
    /// Bytes expected.
    pub total: u64,
}

/// The folder that holds the model.
#[derive(Clone, Debug)]
pub struct ModelStore {
    dir: PathBuf,
}

impl ModelStore {
    /// Keeps the model inside `dir`, which is created when downloading.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Whether the model is downloaded.
    pub async fn status(&self) -> ModelStatus {
        ModelStatus {
            installed: self.installed().is_some(),
            size: TOTAL,
        }
    }

    /// The model files, if they are complete. They were verified before being
    /// given their final names, so the size is enough to detect truncation.
    pub(crate) fn installed(&self) -> Option<ModelFiles> {
        let complete = |source: Source| {
            let path = self.dir.join(source.file);
            std::fs::metadata(&path)
                .is_ok_and(|file| file.len() == source.size)
                .then_some(path)
        };
        Some(ModelFiles {
            speech: complete(SPEECH)?,
            detector: complete(DETECTOR)?,
        })
    }

    /// Downloads and verifies the model. Dropping the future cancels it and
    /// leaves nothing behind.
    ///
    /// # Errors
    ///
    /// Fails if the download or the disk fails, or a file does not match.
    pub async fn download(&self, mut progress: impl FnMut(ModelProgress)) -> Result<(), Error> {
        if self.installed().is_some() {
            return Ok(());
        }
        let failed = |error: reqwest::Error| Error::Download(error.to_string());
        let mut downloaded = 0;
        let mut reported = 0;
        let mut parts = Vec::with_capacity(FILES.len());
        for source in FILES {
            let mut response = reqwest::get(source.url)
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(failed)?;
            let mut part = PartFile::create(&self.dir, source).await?;
            while let Some(chunk) = response.chunk().await.map_err(failed)? {
                part.write(&chunk).await?;
                downloaded += chunk.len() as u64;
                // One report per mebibyte is plenty for a progress bar.
                if downloaded - reported >= 1 << 20 || downloaded == TOTAL {
                    reported = downloaded;
                    progress(ModelProgress {
                        downloaded,
                        total: TOTAL,
                    });
                }
            }
            part.verify().await?;
            parts.push(part);
        }
        // Only once every file is good, so half a model is never kept.
        for part in parts {
            part.keep().await?;
        }
        // Losing this space is no reason to fail: deleting the model retries.
        let _ = fs::remove_file(self.dir.join(RETIRED)).await;
        Ok(())
    }

    /// Removes everything the model left on disk, including older models and
    /// downloads that a crash interrupted.
    ///
    /// # Errors
    ///
    /// Fails if a file exists and cannot be removed.
    pub async fn delete(&self) -> Result<(), Error> {
        for source in FILES {
            remove(&self.dir.join(source.file)).await?;
            remove(&part_path(&self.dir, source)).await?;
        }
        remove(&self.dir.join(RETIRED)).await?;
        // Fails if something else is in the folder, which is then not ours.
        let _ = fs::remove_dir(&self.dir).await;
        Ok(())
    }
}

async fn remove(path: &Path) -> Result<(), Error> {
    match fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn part_path(dir: &Path, source: Source) -> PathBuf {
    dir.join(format!("{}.part", source.file))
}

/// A download in progress, removed unless it finishes and matches.
struct PartFile {
    file: fs::File,
    path: PathBuf,
    target: PathBuf,
    source: Source,
    hash: Sha256,
    written: u64,
}

impl PartFile {
    async fn create(dir: &Path, source: Source) -> Result<Self, Error> {
        fs::create_dir_all(dir).await?;
        let path = part_path(dir, source);
        Ok(Self {
            file: fs::File::create(&path).await?,
            path,
            target: dir.join(source.file),
            source,
            hash: Sha256::new(),
            written: 0,
        })
    }

    async fn write(&mut self, chunk: &[u8]) -> Result<(), Error> {
        self.written += chunk.len() as u64;
        // Never fill the disk with more than was announced.
        if self.written > self.source.size {
            return Err(Error::ModelDamaged);
        }
        self.hash.update(chunk);
        self.file.write_all(chunk).await?;
        Ok(())
    }

    /// Checks that the whole file arrived intact.
    async fn verify(&mut self) -> Result<(), Error> {
        self.file.flush().await?;
        self.file.sync_all().await?;
        let digest: String = std::mem::take(&mut self.hash)
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if self.written != self.source.size || digest != self.source.sha256 {
            return Err(Error::ModelDamaged);
        }
        Ok(())
    }

    /// Gives a verified file its final name.
    async fn keep(self) -> Result<(), Error> {
        fs::rename(&self.path, &self.target).await?;
        Ok(())
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        // Already gone after a successful rename.
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: Source = Source {
        file: "hello.bin",
        url: "",
        size: 5,
        sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    };

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kira-voice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn files(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .expect("reads the folder")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("name")
            })
            .collect()
    }

    fn run<T>(future: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(future)
    }

    #[test]
    fn keeps_a_download_that_matches() {
        let dir = folder("matches");
        run(async {
            let mut part = PartFile::create(&dir, HELLO).await.expect("creates");
            part.write(b"hel").await.expect("writes");
            part.write(b"lo").await.expect("writes");
            part.verify().await.expect("matches");
            part.keep().await.expect("renames");
        });
        assert_eq!(files(&dir), ["hello.bin"]);
        std::fs::remove_dir_all(dir).expect("cleans up");
    }

    #[test]
    fn discards_a_download_that_does_not_match() {
        let dir = folder("damaged");
        run(async {
            let mut part = PartFile::create(&dir, HELLO).await.expect("creates");
            part.write(b"HELLO").await.expect("writes");
            assert!(matches!(part.verify().await, Err(Error::ModelDamaged)));

            let mut part = PartFile::create(&dir, HELLO).await.expect("creates");
            assert!(part.write(b"too long").await.is_err());
        });
        assert!(files(&dir).is_empty());
        std::fs::remove_dir_all(dir).expect("cleans up");
    }

    #[test]
    fn discards_an_abandoned_download() {
        let dir = folder("abandoned");
        run(async {
            let mut part = PartFile::create(&dir, HELLO).await.expect("creates");
            part.write(b"hel").await.expect("writes");
        });
        assert!(files(&dir).is_empty());
        std::fs::remove_dir_all(dir).expect("cleans up");
    }

    #[test]
    fn deleting_leaves_nothing() {
        let dir = folder("deleted");
        std::fs::create_dir_all(&dir).expect("creates");
        for source in FILES {
            std::fs::write(dir.join(source.file), "x").expect("writes");
            std::fs::write(part_path(&dir, source), "x").expect("writes");
        }
        std::fs::write(dir.join(RETIRED), "x").expect("writes");
        run(ModelStore::new(&dir).delete()).expect("deletes");
        assert!(!dir.exists());
    }

    #[test]
    fn half_a_model_is_not_installed() {
        let dir = folder("half");
        std::fs::create_dir_all(&dir).expect("creates");
        let detector = std::fs::File::create(dir.join(DETECTOR.file)).expect("creates");
        detector.set_len(DETECTOR.size).expect("grows");
        assert!(ModelStore::new(&dir).installed().is_none());
        std::fs::remove_dir_all(dir).expect("cleans up");
    }
}
