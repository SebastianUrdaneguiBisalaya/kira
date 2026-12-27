//! The signed-in user's GitHub profile and their contributions of the last
//! year, for a profile page, and the pictures of organizations.

use serde::{Deserialize, Serialize};

use crate::{Error, GitHubAccount, Result};

/// Where GitHub serves profile pictures. Nothing else is downloaded.
const AVATAR_HOST: &str = "https://avatars.githubusercontent.com/";
/// Side of the picture asked for, in pixels.
const AVATAR_SIZE: u32 = 256;
/// A picture of that size is far smaller; anything larger is refused.
const AVATAR_LIMIT: usize = 2 * 1024 * 1024;
/// Side of the picture of an organization, which is only shown as a small icon.
const ICON_SIZE: u32 = 64;
/// A year of days, with room for the partial weeks at both ends.
const MAX_DAYS: usize = 7 * 54;

/// Who the user is on GitHub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Profile {
    /// Their account name.
    pub login: String,
    /// Their display name, if they set one.
    pub name: Option<String>,
    /// Their description, if they wrote one.
    pub bio: Option<String>,
}

/// Contributions of the last year, as on the user's GitHub profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Contributions {
    /// Over the whole year.
    pub total: u32,
    /// Every day of the year, oldest first.
    pub days: Vec<ContributionDay>,
}

/// One day of contributions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(from = "RawDay")]
pub struct ContributionDay {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Commits, issues, pull requests and reviews that day.
    pub count: u32,
    /// From 0 (none) to 4 (most), relative to the user's own year, as GitHub
    /// shades it.
    pub level: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDay {
    date: String,
    contribution_count: u32,
    contribution_level: String,
}

impl From<RawDay> for ContributionDay {
    fn from(raw: RawDay) -> Self {
        let level = match raw.contribution_level.as_str() {
            "FIRST_QUARTILE" => 1,
            "SECOND_QUARTILE" => 2,
            "THIRD_QUARTILE" => 3,
            "FOURTH_QUARTILE" => 4,
            _ => 0,
        };
        Self {
            date: raw.date,
            count: raw.contribution_count,
            level,
        }
    }
}

#[derive(Deserialize)]
struct Data<T> {
    viewer: T,
}

/// Whether GitHub drew the picture, for an account that has none. It does not say so, but it
/// resizes only the uploaded ones: its own are PNG files larger than asked for.
fn is_generated(picture: &[u8]) -> bool {
    // The width comes after the signature and the header of the first chunk.
    picture.starts_with(b"\x89PNG")
        && picture
            .get(16..20)
            .and_then(|width| width.try_into().ok())
            .is_some_and(|width| u32::from_be_bytes(width) > ICON_SIZE)
}

impl GitHubAccount {
    /// The signed-in user's profile.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing or signed out.
    pub async fn profile(&self) -> Result<Profile> {
        let query = "query { viewer { login name bio } }";
        let data: Data<Profile> = self.github.graphql(query, &[], None, None).await?;
        let mut profile = data.viewer;
        // GitHub answers an empty text when there is none.
        profile.name = profile.name.filter(|name| !name.trim().is_empty());
        profile.bio = profile.bio.filter(|bio| !bio.trim().is_empty());
        Ok(profile)
    }

    /// The signed-in user's profile picture, as image bytes. The app shows no
    /// remote content, so it is downloaded here, through `gh`.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing or signed out, or the picture is not on
    /// GitHub's picture server or too large.
    pub async fn avatar(&self) -> Result<Vec<u8>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Viewer {
            avatar_url: String,
        }
        let query = format!("query {{ viewer {{ avatarUrl(size: {AVATAR_SIZE}) }} }}");
        let data: Data<Viewer> = self.github.graphql(&query, &[], None, None).await?;
        self.picture(&data.viewer.avatar_url).await
    }

    /// The picture of the organization `owner`, as image bytes. `None` if it is a personal
    /// account or it has no picture of its own.
    ///
    /// # Errors
    ///
    /// As [`avatar`](Self::avatar), and if there is no such account.
    pub async fn organization_picture(&self, owner: &str) -> Result<Option<Vec<u8>>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Data {
            repository_owner: Option<Owner>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Owner {
            #[serde(rename = "__typename")]
            kind: String,
            avatar_url: String,
        }
        let query = format!(
            "query($owner: String!) {{ repositoryOwner(login: $owner) {{ \
             __typename avatarUrl(size: {ICON_SIZE}) }} }}"
        );
        let variables = [("owner", owner)];
        let data: Data = self.github.graphql(&query, &variables, None, None).await?;
        let found = data
            .repository_owner
            .ok_or_else(|| Error::Response(format!("no account `{owner}`")))?;
        if found.kind != "Organization" {
            return Ok(None);
        }
        let picture = self.picture(&found.avatar_url).await?;
        Ok((!is_generated(&picture)).then_some(picture))
    }

    /// Downloads a profile picture.
    async fn picture(&self, url: &str) -> Result<Vec<u8>> {
        if !url.starts_with(AVATAR_HOST) {
            return Err(Error::Response(format!(
                "unexpected picture address `{url}`"
            )));
        }
        let run = self.github.command(["api", url]).limit(AVATAR_LIMIT);
        let output = self.github.execute(run).await?;
        if output.truncated {
            return Err(Error::Response("the profile picture is too large".into()));
        }
        Ok(output.stdout)
    }

    /// The signed-in user's contributions of the last year, per day, across
    /// every repository, in one query.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing or signed out.
    pub async fn contributions(&self) -> Result<Contributions> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Viewer {
            contributions_collection: Collection,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Collection {
            contribution_calendar: Calendar,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Calendar {
            total_contributions: u32,
            weeks: Vec<Week>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Week {
            contribution_days: Vec<ContributionDay>,
        }
        let query = "query { viewer { contributionsCollection { contributionCalendar { \
                     totalContributions weeks { contributionDays { date contributionCount \
                     contributionLevel } } } } } }";
        let data: Data<Viewer> = self.github.graphql(query, &[], None, None).await?;
        let calendar = data.viewer.contributions_collection.contribution_calendar;
        let mut days: Vec<_> = calendar
            .weeks
            .into_iter()
            .flat_map(|week| week.contribution_days)
            .collect();
        // Bounded even if GitHub ever returned more.
        let excess = days.len().saturating_sub(MAX_DAYS);
        days.drain(..excess);
        Ok(Contributions {
            total: calendar.total_contributions,
            days,
        })
    }
}
