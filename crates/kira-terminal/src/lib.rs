//! Terminals inside the app: a shell on a pseudo-terminal (PTY) in a project
//! or worktree folder.
//!
//! Each [`Terminal`] is independent. Closing or dropping one terminates its
//! shell and everything started from it.

#![warn(missing_docs)]

mod error;
mod process;

use std::{
    ffi::OsString,
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError, mpsc as std_mpsc},
    thread,
    time::Duration,
};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

pub use error::{Error, Result};

use crate::process::Process;

/// Output chunks waiting to be read before the program is made to wait.
const OUTPUT_BUFFER: usize = 64;
/// Input messages waiting to be written.
const INPUT_BUFFER: usize = 64;
const CHUNK_BYTES: usize = 8 * 1024;
/// How long a closing program has to exit on its own.
const CLOSE_GRACE: Duration = Duration::from_millis(500);
/// How long to wait for the last output after the program exits.
const DRAIN_TIME: Duration = Duration::from_millis(200);

/// Size of the visible area, in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Size {
    /// Lines.
    pub rows: u16,
    /// Columns.
    pub cols: u16,
}

impl From<Size> for PtySize {
    fn from(size: Size) -> Self {
        Self {
            rows: size.rows.max(1),
            cols: size.cols.max(1),
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

/// A program to run in place of the user's shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Executable.
    pub path: OsString,
    /// Its arguments.
    pub args: Vec<OsString>,
}

/// What to open.
#[derive(Clone, Debug)]
pub struct TerminalConfig {
    /// Folder it starts in.
    pub dir: PathBuf,
    /// Initial size.
    pub size: Size,
    /// `None` for the user's shell.
    pub program: Option<Program>,
}

/// Something a terminal reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalEvent {
    /// Raw bytes for the screen, including escape sequences.
    Output(Vec<u8>),
    /// The program ended. Nothing follows.
    Exited {
        /// Its exit code.
        code: u32,
    },
}

/// An open terminal.
pub struct Terminal {
    master: Mutex<Box<dyn MasterPty + Send>>,
    input: mpsc::Sender<Vec<u8>>,
    process: Arc<Process>,
}

impl Terminal {
    /// Opens a terminal and returns it with its events. The events must be
    /// read, or the program pauses once the buffer fills.
    ///
    /// # Errors
    ///
    /// Fails if the folder does not exist or the program cannot be started.
    pub async fn open(config: TerminalConfig) -> Result<(Self, mpsc::Receiver<TerminalEvent>)> {
        tokio::task::spawn_blocking(move || spawn(config))
            .await
            .map_err(|_| Error::Interrupted)?
    }

    /// Types into the terminal.
    ///
    /// # Errors
    ///
    /// [`Error::Closed`] if the program is gone.
    pub async fn write(&self, bytes: Vec<u8>) -> Result<()> {
        self.input.send(bytes).await.map_err(|_| Error::Closed)
    }

    /// Tells the program the visible area changed.
    ///
    /// # Errors
    ///
    /// Fails if the system rejects the new size.
    pub fn resize(&self, size: Size) -> Result<()> {
        self.master
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .resize(size.into())
            .map_err(Error::pty)
    }

    /// Ends the program and everything it started, giving them a moment to
    /// exit cleanly.
    ///
    /// # Errors
    ///
    /// Fails only if the task doing it is interrupted.
    pub async fn close(self) -> Result<()> {
        tokio::task::spawn_blocking(move || self.process.terminate(CLOSE_GRACE))
            .await
            .map_err(|_| Error::Interrupted)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // No grace period: this also runs while the app quits.
        self.process.terminate(Duration::ZERO);
    }
}

fn spawn(config: TerminalConfig) -> Result<(Terminal, mpsc::Receiver<TerminalEvent>)> {
    // The PTY library would silently start in the home folder instead.
    if !config.dir.is_dir() {
        return Err(Error::NotADirectory(config.dir));
    }
    let pty = native_pty_system()
        .openpty(config.size.into())
        .map_err(Error::pty)?;

    let mut command = match &config.program {
        Some(program) => {
            let mut command = CommandBuilder::new(&program.path);
            command.args(&program.args);
            command
        }
        None => CommandBuilder::new_default_prog(),
    };
    command.cwd(&config.dir);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");

    let reader = pty.master.try_clone_reader().map_err(Error::pty)?;
    let writer = pty.master.take_writer().map_err(Error::pty)?;
    let child = pty.slave.spawn_command(command).map_err(Error::pty)?;
    // Otherwise the output never ends: we would still hold the other side.
    drop(pty.slave);

    let process = Arc::new(Process::new(child.process_id()));
    // Dropping the terminal from here on also ends the program.
    let (input, inputs) = mpsc::channel(INPUT_BUFFER);
    let terminal = Terminal {
        master: Mutex::new(pty.master),
        input,
        process: Arc::clone(&process),
    };
    let (events, received) = mpsc::channel(OUTPUT_BUFFER);
    // Reading and writing block, so each gets a thread of its own.
    let (reading, finished) = std_mpsc::channel();
    let output = events.clone();
    thread::Builder::new()
        .name("terminal-output".into())
        .spawn(move || forward_output(reader, &output, reading))?;
    thread::Builder::new()
        .name("terminal-input".into())
        .spawn(move || forward_input(writer, inputs))?;
    thread::Builder::new()
        .name("terminal-wait".into())
        .spawn(move || wait(child, &process, &finished, &events))?;
    Ok((terminal, received))
}

/// Sends what the program prints until it closes the terminal.
fn forward_output(
    mut reader: Box<dyn Read + Send>,
    events: &mpsc::Sender<TerminalEvent>,
    // Dropped on return, which tells that all output was sent.
    _reading: std_mpsc::Sender<()>,
) {
    let mut chunk = [0; CHUNK_BYTES];
    while let Ok(read @ 1..) = reader.read(&mut chunk) {
        let event = TerminalEvent::Output(chunk[..read].to_vec());
        if events.blocking_send(event).is_err() {
            break;
        }
    }
}

/// Writes input until the terminal is dropped.
fn forward_input(mut writer: Box<dyn Write + Send>, mut inputs: mpsc::Receiver<Vec<u8>>) {
    while let Some(bytes) = inputs.blocking_recv() {
        if writer
            .write_all(&bytes)
            .and_then(|()| writer.flush())
            .is_err()
        {
            break;
        }
    }
}

/// Reaps the program and reports how it ended.
fn wait(
    mut child: Box<dyn Child + Send + Sync>,
    process: &Process,
    output_finished: &std_mpsc::Receiver<()>,
    events: &mpsc::Sender<TerminalEvent>,
) {
    let status = child.wait();
    process.mark_exited();
    // A program left in the background can keep the output open forever.
    let _ = output_finished.recv_timeout(DRAIN_TIME);
    let code = status.map_or(1, |status| status.exit_code());
    // Fails only if nobody is listening anymore.
    let _ = events.blocking_send(TerminalEvent::Exited { code });
}
