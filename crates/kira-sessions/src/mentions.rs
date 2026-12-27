//! Agents that a message mentions, such as `@codex`.
//!
//! The message goes whole to the agent of the session, which gives each of them its task. Kira
//! says what the mentions mean, and tells the user about those that got nothing to do.

use std::fmt::Write;

use kira_core::{ProviderId, TOOL_SERVER};

use crate::{Change, Error, Result, SessionManager, Shared, slot::Slot, tasks::START};

impl SessionManager {
    /// Checks that tasks can be given to all these agents. Returns each once.
    pub(crate) async fn checked_mentions(
        &self,
        provider: &ProviderId,
        mentions: &[ProviderId],
    ) -> Result<Vec<ProviderId>> {
        let mut agents: Vec<ProviderId> = Vec::new();
        if mentions.is_empty() {
            return Ok(agents);
        }
        if !self.driver(provider)?.capabilities().tools {
            return Err(Error::NoTools);
        }
        let able = self.task_agents().await?;
        for agent in mentions {
            if !able.iter().any(|driver| &driver.id() == agent) {
                return Err(Error::UnknownProvider(agent.clone()));
            }
            if !agents.contains(agent) {
                agents.push(agent.clone());
            }
        }
        Ok(agents)
    }
}

/// What the agent of the session is told after a message with mentions. It goes at the end, since
/// a command counts only at the start.
pub(crate) fn note(agents: &[ProviderId]) -> String {
    let mut names = String::new();
    for agent in agents {
        let separator = if names.is_empty() { "" } else { ", " };
        // Writing to a string cannot fail.
        let _ = write!(names, "{separator}`@{agent}`");
    }
    format!(
        "\n\n<note_from_kira>\nKira adds this note; the user did not write it. In the message \
         above, {names} mean other agents, not you, also if one has your name. Give each of them \
         what the user asks it with the tool `{START}` of the MCP server `{TOOL_SERVER}`: one \
         task for each thing asked, all at once unless one needs the result of another. They see \
         neither this conversation nor its images, so write everything they need in the prompt. \
         Do not do their part yourself. Do what the user asks of you, if anything. When you have \
         all the results, answer the user with them together, saying which agent each one comes \
         from.\n</note_from_kira>"
    )
}

/// Tells the user about the agents that were mentioned and got no task, once nothing is left that
/// could still start them.
pub(crate) async fn report_not_started(shared: &Shared, slot: &Slot) -> Result<()> {
    // The agent goes on when a task ends, and may start the others then.
    if shared.registry().children.contains_key(&slot.id) {
        return Ok(());
    }
    let mut outcome = Ok(());
    for (message_id, agents) in slot.take_mentions() {
        let saved = shared.storage.set_not_started(message_id, agents.clone());
        // Announced even if saving fails: the user has to know.
        outcome = outcome.and(saved.await);
        shared.publish(&slot.id, Change::NotStarted { message_id, agents });
    }
    Ok(outcome?)
}
