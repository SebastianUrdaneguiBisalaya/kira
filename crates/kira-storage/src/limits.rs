//! The latest usage limits of each provider's account.

use kira_core::{ProviderId, UsageLimit};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::{Result, Storage};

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
    /// Replaces the limits of `provider`. It is the one that reported them, which in a session
    /// can be a guest and not the session's own.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_usage_limits(
        &self,
        provider: ProviderId,
        limits: Vec<UsageLimit>,
    ) -> Result<()> {
        self.run(move |connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "DELETE FROM usage_limits WHERE provider = ?1",
                [provider.as_str()],
            )?;
            for limit in limits {
                transaction.execute(
                    "INSERT OR REPLACE INTO usage_limits
                        (provider, window_minutes, used_percent, resets_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        provider.as_str(),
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
    use super::*;

    #[tokio::test]
    async fn keeps_the_latest_limits_of_each_provider() {
        let storage = Storage::open_in_memory().await.expect("opens");
        let limit = |used_percent| UsageLimit {
            window_minutes: 300,
            used_percent,
            resets_at: None,
        };

        for (provider, used) in [("one", 10.0), ("two", 50.0), ("one", 20.0)] {
            storage
                .save_usage_limits(ProviderId::new(provider), vec![limit(used)])
                .await
                .expect("saves");
        }

        let of = |provider, used| ProviderLimits {
            provider: ProviderId::new(provider),
            limits: vec![limit(used)],
        };
        assert_eq!(
            storage.usage_limits().await.expect("reads"),
            [of("one", 20.0), of("two", 50.0)]
        );
    }
}
