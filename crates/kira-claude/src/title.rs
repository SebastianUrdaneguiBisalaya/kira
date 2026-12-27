//! Asks the CLI for the title of a conversation, as it does for its own.

use std::path::Path;

use kira_core::Result;
use serde::Deserialize;
use serde_json::json;

use crate::commands;

#[derive(Deserialize)]
struct Answer {
    /// Missing if the model gave none.
    title: Option<String>,
}

/// A title for the conversation that starts with `message`. The CLI chooses a small model.
pub(crate) async fn write(
    program: &Path,
    working_dir: &Path,
    message: &str,
) -> Result<Option<String>> {
    let request = json!({
        "subtype": "generate_session_title",
        "description": message,
        // It is for a conversation of Kira, not for one the CLI saved.
        "persist": false,
    });
    let answer: Answer = commands::ask(program, working_dir, &commands::ALONE, &request).await?;
    Ok(answer.title)
}
