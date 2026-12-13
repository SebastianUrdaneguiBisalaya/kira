//! Asks the CLI which commands and skills it offers in a folder.

use std::{path::Path, process::Stdio, time::Duration};

use kira_core::{Error, Result, SlashCommand, hide_console};
use serde::Deserialize;
use serde_json::json;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
    time::timeout,
};

use crate::{process::ProcessTree, spawn_error};

const TIME_LIMIT: Duration = Duration::from_secs(30);
const MAX_ANSWER_BYTES: u64 = 8 * 1024 * 1024;
const REQUEST_ID: &str = "kira-commands";

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: String,
    response: Option<Response>,
}

/// The answer also describes the account; only the commands are read.
#[derive(Deserialize)]
struct Response {
    request_id: String,
    response: Option<Initialized>,
}

#[derive(Deserialize)]
struct Initialized {
    #[serde(default)]
    commands: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default, rename = "argumentHint")]
    argument_hint: String,
}

/// Starts the CLI just long enough to ask. No message is sent to a model.
pub(crate) async fn list(program: &Path, working_dir: &Path) -> Result<Vec<SlashCommand>> {
    let mut command = Command::new(program);
    command
        .args([
            "--print",
            "--input-format=stream-json",
            "--output-format=stream-json",
            "--verbose",
            "--no-session-persistence",
        ])
        .current_dir(working_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    hide_console(command.as_std_mut());
    #[cfg(unix)]
    command.process_group(0);
    // Ends the CLI however this function returns.
    let mut tree = ProcessTree::new(command.spawn().map_err(spawn_error)?);
    let (Some(mut stdin), Some(stdout)) = (tree.child.stdin.take(), tree.child.stdout.take())
    else {
        return Err(Error::SessionClosed);
    };

    let request = json!({
        "type": "control_request",
        "request_id": REQUEST_ID,
        "request": { "subtype": "initialize" },
    });
    timeout(TIME_LIMIT, async {
        stdin.write_all(format!("{request}\n").as_bytes()).await?;
        stdin.flush().await?;
        let mut lines = BufReader::new(stdout.take(MAX_ANSWER_BYTES)).lines();
        while let Some(line) = lines.next_line().await? {
            if let Some(commands) = parse(&line) {
                return Ok(commands);
            }
        }
        Err(Error::SessionClosed)
    })
    .await
    .map_err(|_| Error::Timeout)?
}

/// The commands, if this line is the answer to our request.
fn parse(line: &str) -> Option<Vec<SlashCommand>> {
    let line: Line = serde_json::from_str(line).ok()?;
    let response = line.response.filter(|_| line.kind == "control_response")?;
    if response.request_id != REQUEST_ID {
        return None;
    }
    Some(
        response
            .response?
            .commands
            .into_iter()
            .map(|entry| SlashCommand {
                name: entry.name,
                description: entry.description,
                argument_hint: entry.argument_hint,
            })
            .collect(),
    )
}
