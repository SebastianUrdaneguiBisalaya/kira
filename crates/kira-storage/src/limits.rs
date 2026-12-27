//! The latest usage limits of each provider's account.

use kira_core::{ProviderId, UsageLimit};
use rusqlite::{Connection, params};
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

/// Takes the limits of `provider`, or of all of them, as if their windows had started over: they
/// exist, but how much of them is used is unknown until the provider says it again. The account
/// is also used outside Kira, so what was reported long ago says nothing.
pub(crate) fn expire(connection: &Connection, provider: Option<&str>) -> Result<()> {
    connection.execute(
        "UPDATE usage_limits SET resets_at = 0 WHERE ?1 IS NULL OR provider = ?1",
        [provider],
    )?;
    Ok(())
}

impl Storage {
    /// Forgets how much of the limits of `provider` is used, but not which ones it has.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn expire_usage_limits(&self, provider: ProviderId) -> Result<()> {
        self.run(move |connection| expire(connection, Some(provider.as_str())))
            .await
    }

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

    #[tokio::test]
    async fn forgets_what_was_used_but_not_the_windows() {
        let storage = Storage::open_in_memory().await.expect("opens");
        for provider in ["one", "two"] {
            let limit = UsageLimit {
                window_minutes: 300,
                used_percent: 10.0,
                resets_at: Some(i64::MAX),
            };
            let saved = storage.save_usage_limits(ProviderId::new(provider), vec![limit]);
            saved.await.expect("saves");
        }
        let resets = async || {
            let limits = storage.usage_limits().await.expect("reads");
            limits
                .iter()
                .map(|item| item.limits[0].resets_at)
                .collect::<Vec<_>>()
        };

        let one = ProviderId::new("one");
        storage.expire_usage_limits(one).await.expect("expires");
        assert_eq!(resets().await, [Some(0), Some(i64::MAX)]);

        // What opening the database does.
        let all = storage.run(|connection| expire(connection, None));
        all.await.expect("expires");
        assert_eq!(resets().await, [Some(0), Some(0)]);
    }
}
