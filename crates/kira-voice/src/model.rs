//! The speech model file: downloading, verifying and deleting it.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::{fs, io::AsyncWriteExt};
use ts_rs::TS;

use crate::Error;

/// Whisper `base`, multilingual. Pinned to a revision so the file never
/// changes under us.
const BASE: Source = Source {
    file: "ggml-base.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.bin",
    size: 147_951_465,
    sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
};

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
            size: BASE.size,
        }
    }

    /// The model file, if it is complete. It was verified before being given
    /// its final name, so the size is enough to detect truncation.
    pub(crate) fn installed(&self) -> Option<PathBuf> {
        let path = self.dir.join(BASE.file);
        std::fs::metadata(&path)
            .is_ok_and(|file| file.len() == BASE.size)
            .then_some(path)
    }

    /// Downloads and verifies the model. Dropping the future cancels it and
    /// leaves nothing behind.
    ///
    /// # Errors
    ///
    /// Fails if the download or the disk fails, or the file does not match.
    pub async fn download(&self, mut progress: impl FnMut(ModelProgress)) -> Result<(), Error> {
        if self.installed().is_some() {
            return Ok(());
        }
        let failed = |error: reqwest::Error| Error::Download(error.to_string());
        let mut response = reqwest::get(BASE.url)
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(failed)?;

        let mut part = PartFile::create(&self.dir, BASE).await?;
        let mut reported = 0;
        while let Some(chunk) = response.chunk().await.map_err(failed)? {
            part.write(&chunk).await?;
            // One report per mebibyte is plenty for a progress bar.
            if part.written - reported >= 1 << 20 || part.written == BASE.size {
                reported = part.written;
                progress(ModelProgress {
                    downloaded: part.written,
                    total: BASE.size,
                });
            }
        }
        part.finish().await
    }

    /// Removes the model to free disk space.
    ///
    /// # Errors
    ///
    /// Fails if the file exists and cannot be removed.
    pub async fn delete(&self) -> Result<(), Error> {
        match fs::remove_file(self.dir.join(BASE.file)).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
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
        let path = dir.join(format!("{}.part", source.file));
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

    async fn finish(mut self) -> Result<(), Error> {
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
            part.finish().await.expect("matches");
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
            assert!(matches!(part.finish().await, Err(Error::ModelDamaged)));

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
}
