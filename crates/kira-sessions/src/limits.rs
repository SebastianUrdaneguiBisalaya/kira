//! Reads the usage limits of the providers' accounts, which are also used outside Kira.

use std::time::{Duration, Instant};

use kira_core::ProviderId;

use crate::{Result, SessionManager};

/// How long what a provider said is good for. Asking starts a process.
const KEPT: Duration = Duration::from_secs(5 * 60);

impl SessionManager {
    /// Asks `provider` for the limits of its account and saves them, unless it was asked a moment
    /// ago. No message is sent to a model.
    ///
    /// # Errors
    ///
    /// Fails if the provider is unknown or does not say them. What it said before is forgotten,
    /// since it may no longer be true.
    pub async fn refresh_usage_limits(&self, provider: &ProviderId) -> Result<()> {
        let driver = self.driver(provider)?;
        {
            // Noted before asking, so asking twice at once starts one process, and one that fails
            // is not started again and again.
            let mut asked = self.shared.limits_asked();
            if asked.get(provider).is_some_and(|at| at.elapsed() < KEPT) {
                return Ok(());
            }
            asked.insert(provider.clone(), Instant::now());
        }
        let storage = &self.shared.storage;
        match driver.limits().await {
            Ok(limits) => storage.save_usage_limits(provider.clone(), limits).await?,
            Err(error) => {
                storage.expire_usage_limits(provider.clone()).await?;
                return Err(error.into());
            }
        }
        Ok(())
    }
}
