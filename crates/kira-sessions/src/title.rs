//! Gives a new session a title that says what it is about, instead of how its message starts.

use kira_core::SessionId;

use crate::{Change, Result, SessionManager};

/// How much of the message is read. The start says what it is about; the rest may be a long log.
const MAX_MESSAGE_CHARS: usize = 2000;
/// As long as a title the user writes can be.
const MAX_TITLE_CHARS: usize = 120;

impl SessionManager {
    /// Asks the agent of a new session for a title, from its first `message`, and saves it
    /// unless the user renamed the session meanwhile. Does nothing if the user turned it off, or
    /// if there is nothing to write it from: no text, or a command, whose name already says it.
    /// It takes a while and is apart from the session, which does not wait for it.
    ///
    /// # Errors
    ///
    /// Fails if the session does not exist or its agent gives no answer. The title stays.
    pub async fn generate_title(&self, id: &SessionId, message: &str) -> Result<()> {
        let storage = &self.shared.storage;
        let message = message.trim();
        if message.is_empty()
            || message.starts_with('/')
            || !storage.settings().await?.generate_titles
        {
            return Ok(());
        }
        let record = storage.session(id.clone()).await?;
        let start = message
            .char_indices()
            .nth(MAX_MESSAGE_CHARS)
            .map_or(message, |(end, _)| &message[..end]);
        let written = self.driver(&record.provider)?.title(start).await?;
        let Some(title) = written.as_deref().and_then(clean) else {
            return Ok(());
        };
        let replaced = storage.replace_session_title(id.clone(), record.title, title);
        if replaced.await? {
            self.shared.publish(id, Change::Title);
        }
        Ok(())
    }
}

/// A title in one line and of a reasonable length, if there is anything in it.
fn clean(title: &str) -> Option<String> {
    let line = title.lines().map(str::trim).find(|line| !line.is_empty())?;
    let title: String = line.chars().take(MAX_TITLE_CHARS).collect();
    Some(title.trim_end().to_owned())
}
