//! The latest usage limits of each provider's account.

use kira_core::{ProviderId, SessionId, UsageLimit};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, Storage};

/// What one provider last said about its account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ProviderLimits {
    /// The provider.
    pub provider: ProviderId,
    /// Its windows, shortest first.
    pub limits: Vec<UsageLimit>,
}

impl Storage {
    /// Replaces the limits of the provider that runs `session`.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if there is no such session.
    pub async fn save_usage_limits(
        &self,
        session: SessionId,
        limits: Vec<UsageLimit>,
    ) -> Result<()> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            let provider: String = transaction
                .query_row(
                    "SELECT provider FROM sessions WHERE id = ?1",
                    [session.as_str()],
                    |row| row.get(0),
                )
                .optional()?
                .ok_or(Error::NotFound)?;
            transaction.execute("DELETE FROM usage_limits WHERE provider = ?1", [&provider])?;
            for limit in limits {
                transaction.execute(
                    "INSERT OR REPLACE INTO usage_limits
                        (provider, window_minutes, used_percent, resets_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        provider,
                        limit.window_minutes,
                        limit.used_percent,
                        limit.resets_at
                    ],
                )?;
            }
            transaction.commit()?;
            Ok(())
        })
        .await
    }

    /// The latest limits of every provider that reported any.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn usage_limits(&self) -> Result<Vec<ProviderLimits>> {
        self.run(|connection| {
            let mut statement = connection.prepare_cached(
                "SELECT provider, window_minutes, used_percent, resets_at
                 FROM usage_limits ORDER BY provider, window_minutes",
            )?;
            let mut rows = statement.query([])?;
            let mut providers: Vec<ProviderLimits> = Vec::new();
            while let Some(row) = rows.next()? {
                let provider: String = row.get(0)?;
                let limit = UsageLimit {
                    window_minutes: row.get(1)?,
                    used_percent: row.get(2)?,
                    resets_at: row.get(3)?,
                };
                match providers.last_mut() {
                    Some(last) if last.provider.as_str() == provider => last.limits.push(limit),
                    _ => providers.push(ProviderLimits {
                        provider: ProviderId::new(provider),
                        limits: vec![limit],
                    }),
                }
            }
            Ok(providers)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use kira_core::{ModelId, PermissionMode};

    use super::*;
    use crate::NewSession;

    #[tokio::test]
    async fn keeps_the_latest_limits_after_the_session_is_deleted() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let project = storage
            .add_project("p".into(), "/p".into())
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
                working_dir: "/p".into(),
                branch: None,
            })
            .await
            .expect("session")
            .id;
        let limit = |used_percent| UsageLimit {
            window_minutes: 300,
            used_percent,
            resets_at: None,
        };

        for used in [10.0, 20.0] {
            storage
                .save_usage_limits(session.clone(), vec![limit(used)])
                .await
                .expect("saves");
        }
        storage.delete_session(session).await.expect("deletes");

        assert_eq!(
            storage.usage_limits().await.expect("reads"),
            [ProviderLimits {
                provider: ProviderId::new("fake"),
                limits: vec![limit(20.0)],
            }]
        );
    }
}
