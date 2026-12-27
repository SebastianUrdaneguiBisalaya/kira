//! What the CLI offers and says of the account: models, skills and limits. Asking sends no message to a model.

use std::path::Path;

use kira_core::{Model, ModelId, PermissionMode, Result, SlashCommand, UsageLimit};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    EFFORTS,
    connection::{Client, Connection},
    parser::{LimitParams, Parser},
    read,
};

/// The command that summarizes the conversation, which is not a skill.
pub(crate) const COMPACT: &str = "compact";

/// Pages of models read at most, in case the CLI never says it is done.
const MAX_PAGES: usize = 20;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Models {
    data: Vec<Entry>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    model: String,
    display_name: String,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    supported_reasoning_efforts: Vec<EffortOption>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EffortOption {
    reasoning_effort: String,
}

/// The models of the user's account, the one the CLI recommends first.
pub(crate) async fn models(program: &Path, dir: &Path) -> Result<Vec<Model>> {
    ask(program, dir, async |client| {
        let mut models = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let page = json!({ "cursor": cursor });
            let page: Models = read(client.request("model/list", page).await?)?;
            models.extend(
                page.data
                    .into_iter()
                    .filter(|entry| !entry.hidden)
                    .map(model),
            );
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        Ok(models)
    })
    .await
}

fn model(entry: Entry) -> Model {
    let accepted = entry.supported_reasoning_efforts;
    Model {
        id: ModelId::new(entry.model),
        name: entry.display_name,
        efforts: EFFORTS
            .iter()
            .filter(|(_, name)| {
                accepted
                    .iter()
                    .any(|option| option.reasoning_effort == *name)
            })
            .map(|(effort, _)| *effort)
            .collect(),
    }
}

#[derive(Deserialize)]
struct Skills {
    data: Vec<Folder>,
}

#[derive(Deserialize)]
struct Folder {
    #[serde(default)]
    skills: Vec<Skill>,
}

/// A skill the agent can use in a folder.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Skill {
    pub(crate) name: String,
    pub(crate) path: String,
    #[serde(default)]
    description: String,
    short_description: Option<String>,
    enabled: bool,
}

/// The skills enabled in a folder.
pub(crate) async fn skills(client: &Client, dir: &Path) -> Result<Vec<Skill>> {
    let answer: Value = client
        .request("skills/list", json!({ "cwds": [dir] }))
        .await?;
    let found: Skills = read(answer)?;
    let skills = found.data.into_iter().flat_map(|folder| folder.skills);
    Ok(skills.filter(|skill| skill.enabled).collect())
}

/// What the user can call with `/` in a folder.
pub(crate) async fn commands(program: &Path, dir: &Path) -> Result<Vec<SlashCommand>> {
    let skills = ask(program, dir, async |client| skills(client, dir).await).await?;
    let compact = SlashCommand {
        name: COMPACT.to_owned(),
        description: "Summarize the conversation to free up context".to_owned(),
        argument_hint: String::new(),
    };
    let skills = skills.into_iter().map(|skill| SlashCommand {
        name: skill.name,
        description: skill.short_description.unwrap_or(skill.description),
        argument_hint: String::new(),
    });
    Ok([compact].into_iter().chain(skills).collect())
}

/// The usage limits of the account.
pub(crate) async fn limits(program: &Path, dir: &Path) -> Result<Vec<UsageLimit>> {
    ask(program, dir, async |client| {
        let answer = client
            .request("account/rateLimits/read", Value::Null)
            .await?;
        Ok(read::<LimitParams>(answer)?.limits())
    })
    .await
}

/// Runs the CLI just long enough to ask it something.
async fn ask<T>(
    program: &Path,
    dir: &Path,
    question: impl AsyncFnOnce(&Client) -> Result<T>,
) -> Result<T> {
    let parser = Parser::new(PermissionMode::Plan, dir.to_path_buf())?;
    // Kept until the end: without a reader the connection closes.
    let (connection, _events) = Connection::open(program, dir, parser).await?;
    let answer = question(&connection.client).await;
    connection.stop().await?;
    answer
}
