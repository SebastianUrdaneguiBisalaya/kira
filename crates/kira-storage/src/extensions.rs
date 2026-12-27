//! Which skills and MCP tools each turn used, for showing them again and for
//! totals per project.

use kira_core::{ExtensionUse, MAX_PAGE, SessionId, ToolKind};
use rusqlite::{Row, params, params_from_iter, types::Type};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, Storage};

/// Different skills and MCP tools kept per turn; a turn rarely uses more.
pub const MAX_EXTENSIONS: usize = 100;

/// What one turn used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct TurnExtensions {
    /// The user's message that started the turn.
    pub message_id: i64,
    /// Skills and MCP tools, most used first.
    pub uses: Vec<ExtensionUse>,
}

/// The skill or MCP tool in the columns `kind`, `name`, `server` and `plugin`.
pub(crate) fn tool_from_row(row: &Row<'_>) -> rusqlite::Result<ToolKind> {
    let kind: String = row.get("kind")?;
    let name: String = row.get("name")?;
    let plugin: Option<String> = row.get("plugin")?;
    match kind.as_str() {
        "skill" => Ok(ToolKind::Skill { name, plugin }),
        "mcp" => Ok(ToolKind::Mcp {
            server: row.get::<_, Option<String>>("server")?.unwrap_or_default(),
            tool: name,
            plugin,
        }),
        other => Err(rusqlite::Error::FromSqlConversionFailure(
            0,
            Type::Text,
            format!("unknown extension kind `{other}`").into(),
        )),
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<(i64, ExtensionUse)> {
    Ok((
        row.get("message_id")?,
        ExtensionUse {
            tool: tool_from_row(row)?,
            count: row.get("count")?,
        },
    ))
}

impl Storage {
    /// Saves what a turn used. Built-in tools are skipped, and at most
    /// [`MAX_EXTENSIONS`] are kept.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if the message is not one of the session's.
    pub async fn save_extensions(
        &self,
        session: SessionId,
        message_id: i64,
        uses: Vec<ExtensionUse>,
    ) -> Result<()> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let exists: bool = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM messages WHERE id = ?1 AND session_id = ?2)",
                params![message_id, session.as_str()],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(Error::NotFound);
            }
            {
                let mut insert = transaction.prepare_cached(
                    "INSERT INTO extension_uses
                        (session_id, message_id, kind, name, server, plugin, count)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )?;
                // Again for the statistics, which stay when the session is deleted.
                let mut keep = transaction.prepare_cached(
                    "INSERT INTO extension_history
                        (project_name, project_path, provider, kind, name, server, plugin, count)
                     SELECT projects.name, projects.path, sessions.provider, ?2, ?3, ?4, ?5, ?6
                     FROM sessions JOIN projects ON projects.id = sessions.project_id
                     WHERE sessions.id = ?1",
                )?;
                for used in uses.iter().take(MAX_EXTENSIONS) {
                    let (kind, name, server, plugin) = match &used.tool {
                        ToolKind::Builtin => continue,
                        ToolKind::Skill { name, plugin } => ("skill", name, None, plugin),
                        ToolKind::Mcp {
                            server,
                            tool,
                            plugin,
                        } => ("mcp", tool, Some(server), plugin),
                    };
                    insert.execute(params![
                        session.as_str(),
                        message_id,
                        kind,
                        name,
                        server,
                        plugin,
                        used.count,
                    ])?;
                    keep.execute(params![
                        session.as_str(),
                        kind,
                        name,
                        server,
                        plugin,
                        used.count,
                    ])?;
                }
            }
            transaction.commit()?;
            Ok(())
        })
        .await
    }

    /// What the turns started by `message_ids` used, for a page of history.
    /// Turns that used nothing are left out. At most
    /// [`MAX_PAGE`] messages are looked up.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn extensions(
        &self,
        session: SessionId,
        mut message_ids: Vec<i64>,
    ) -> Result<Vec<TurnExtensions>> {
        message_ids.truncate(MAX_PAGE as usize);
        self.run(move |connection| {
            if message_ids.is_empty() {
                return Ok(Vec::new());
            }
            let marks = vec!["?"; message_ids.len()].join(",");
            let sql = format!(
                "SELECT * FROM extension_uses
                 WHERE session_id = ? AND message_id IN ({marks})
                 ORDER BY message_id, count DESC, id"
            );
            let mut statement = connection.prepare(&sql)?;
            let values = std::iter::once(rusqlite::types::Value::from(session.as_str().to_owned()))
                .chain(message_ids.into_iter().map(rusqlite::types::Value::from));
            let rows = statement
                .query_map(params_from_iter(values), from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut turns: Vec<TurnExtensions> = Vec::new();
            for (message_id, used) in rows {
                match turns.last_mut() {
                    Some(turn) if turn.message_id == message_id => turn.uses.push(used),
                    _ => turns.push(TurnExtensions {
                        message_id,
                        uses: vec![used],
                    }),
                }
            }
            Ok(turns)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use kira_core::{Message, ModelId, PermissionMode, ProviderId, Role};

    use super::*;
    use crate::NewSession;

    fn used(tool: ToolKind, count: u32) -> ExtensionUse {
        ExtensionUse { tool, count }
    }

    #[tokio::test]
    async fn stores_what_each_turn_used() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let project = storage
            .add_project("code".into(), "/code".into())
            .await
            .expect("project");
        let session = storage
            .create_session(NewSession {
                project_id: project.id,
                title: "t".into(),
                provider: ProviderId::new("fake"),
                model: ModelId::new("fake-model"),
                permission_mode: PermissionMode::Ask,
                effort: None,
                working_dir: "/code".into(),
                branch: None,
            })
            .await
            .expect("session")
            .id;
        let mut ids = Vec::new();
        for text in ["one", "two"] {
            let message = Message {
                role: Role::User,
                text: text.into(),
            };
            let stored = storage
                .append_message(session.clone(), message)
                .await
                .expect("saves");
            ids.push(stored.id);
        }
        let skill = ToolKind::Skill {
            name: "github".into(),
            plugin: None,
        };
        let mcp = ToolKind::Mcp {
            server: "context-mode".into(),
            tool: "ctx_search".into(),
            plugin: Some("context-mode".into()),
        };
        storage
            .save_extensions(
                session.clone(),
                ids[1],
                vec![
                    used(skill.clone(), 1),
                    used(ToolKind::Builtin, 9),
                    used(mcp.clone(), 3),
                ],
            )
            .await
            .expect("saves");

        let turns = storage
            .extensions(session.clone(), ids.clone())
            .await
            .expect("reads");

        assert_eq!(
            turns,
            [TurnExtensions {
                message_id: ids[1],
                uses: vec![used(mcp, 3), used(skill, 1)],
            }]
        );
        let elsewhere = storage
            .save_extensions(SessionId::new("other"), ids[0], Vec::new())
            .await;
        assert!(matches!(elsewhere, Err(Error::NotFound)));
    }
}
