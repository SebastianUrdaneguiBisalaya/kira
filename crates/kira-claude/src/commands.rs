//! Asks the CLI what it offers: commands and skills of a folder, and names of models.

use std::{path::Path, process::Stdio, time::Duration};

use kira_core::{Error, ProcessTree, Result, SlashCommand, agent_command};
use serde::Deserialize;
use serde_json::json;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    time::timeout,
};

use crate::spawn_error;

const TIME_LIMIT: Duration = Duration::from_secs(30);
const MAX_ANSWER_BYTES: u64 = 8 * 1024 * 1024;
const REQUEST_ID: &str = "kira-commands";

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: String,
    response: Option<Response>,
}

/// The answer also describes the account; only the commands and the models are read.
#[derive(Deserialize)]
struct Response {
    request_id: String,
    response: Option<Initialized>,
}

#[derive(Deserialize)]
struct Initialized {
    #[serde(default)]
    commands: Vec<Entry>,
    #[serde(default)]
    models: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    #[serde(default)]
    value: String,
    #[serde(default, rename = "displayName")]
    display_name: String,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default, rename = "argumentHint")]
    argument_hint: String,
}

/// What the user can call with `/` in a folder.
pub(crate) async fn list(program: &Path, working_dir: &Path) -> Result<Vec<SlashCommand>> {
    let offered = ask(program, working_dir).await?;
    Ok(offered
        .commands
        .into_iter()
        .map(|entry| SlashCommand {
            name: entry.name,
            description: entry.description,
            argument_hint: entry.argument_hint,
        })
        .collect())
}

/// Each model the CLI accepts and its display name, which says the version.
pub(crate) async fn model_names(
    program: &Path,
    working_dir: &Path,
) -> Result<Vec<(String, String)>> {
    let offered = ask(program, working_dir).await?;
    Ok(offered
        .models
        .into_iter()
        .filter(|entry| !entry.display_name.is_empty())
        .map(|entry| (entry.value, entry.display_name))
        .collect())
}

/// Starts the CLI just long enough to ask. No message is sent to a model.
async fn ask(program: &Path, working_dir: &Path) -> Result<Initialized> {
    let mut command = agent_command(program, working_dir);
    command
        .args([
            "--print",
            "--input-format=stream-json",
            "--output-format=stream-json",
            "--verbose",
            "--no-session-persistence",
        ])
        .stderr(Stdio::null());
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
            if let Some(offered) = parse(&line) {
                return Ok(offered);
            }
        }
        Err(Error::SessionClosed)
    })
    .await
    .map_err(|_| Error::Timeout)?
}

/// What the CLI offers, if this line is the answer to our request.
fn parse(line: &str) -> Option<Initialized> {
    let line: Line = serde_json::from_str(line).ok()?;
    let response = line.response.filter(|_| line.kind == "control_response")?;
    if response.request_id != REQUEST_ID {
        return None;
    }
    response.response
}
