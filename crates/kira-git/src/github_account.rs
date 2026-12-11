//! Every repository the user can reach, without a local copy.

use std::{
    env,
    path::{Path, PathBuf},
    time::Duration,
};

use kira_core::{Page, page_size};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    Error, GitHub, Repository, Result, create_project_folder, github,
    project::check_repository_name,
};

/// Largest page GitHub's API returns.
const MAX_PER_PAGE: u32 = 100;
/// Large repositories take a while to download.
const CLONE_TIME_LIMIT: Duration = Duration::from_secs(30 * 60);

const REPOSITORY_FIELDS: &str = "nameWithOwner description url homepageUrl isPrivate isFork \
    isArchived pushedAt primaryLanguage { name } defaultBranchRef { name } \
    repositoryTopics(first: 20) { nodes { topic { name } } } \
    issues(states: OPEN) { totalCount } pullRequests(states: OPEN) { totalCount }";

/// A repository on GitHub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", from = "RawRepository")]
pub struct RemoteRepository {
    /// `owner/name`.
    pub full_name: String,
    /// Short description, if any.
    pub description: Option<String>,
    /// Keywords.
    pub topics: Vec<String>,
    /// Page on GitHub.
    pub url: String,
    /// Website set on the repository.
    pub homepage: Option<String>,
    /// Only visible to invited people.
    pub private: bool,
    /// Copied from another repository.
    pub fork: bool,
    /// Read-only.
    pub archived: bool,
    /// Main programming language.
    pub language: Option<String>,
    /// `None` while it has no commits.
    pub default_branch: Option<String>,
    /// Last push, in RFC 3339.
    pub pushed_at: Option<String>,
    /// Open issues.
    pub open_issues: u64,
    /// Open pull requests.
    pub open_pull_requests: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRepository {
    name_with_owner: String,
    description: Option<String>,
    url: String,
    homepage_url: Option<String>,
    is_private: bool,
    is_fork: bool,
    is_archived: bool,
    pushed_at: Option<String>,
    primary_language: Option<Named>,
    default_branch_ref: Option<Named>,
    repository_topics: Nodes<Topic>,
    issues: Count,
    pull_requests: Count,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[derive(Deserialize)]
struct Topic {
    topic: Named,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Count {
    total_count: u64,
}

impl From<RawRepository> for RemoteRepository {
    fn from(raw: RawRepository) -> Self {
        let filled = |text: Option<String>| text.filter(|text| !text.is_empty());
        Self {
            full_name: raw.name_with_owner,
            description: filled(raw.description),
            topics: raw
                .repository_topics
                .nodes
                .into_iter()
                .map(|node| node.topic.name)
                .collect(),
            url: raw.url,
            homepage: filled(raw.homepage_url),
            private: raw.is_private,
            fork: raw.is_fork,
            archived: raw.is_archived,
            language: raw.primary_language.map(|language| language.name),
            default_branch: raw.default_branch_ref.map(|branch| branch.name),
            pushed_at: raw.pushed_at,
            open_issues: raw.issues.total_count,
            open_pull_requests: raw.pull_requests.total_count,
        }
    }
}

/// A commit as listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", from = "RawCommit")]
pub struct CommitSummary {
    /// Full commit id.
    pub id: String,
    /// First line of the message.
    pub title: String,
    /// GitHub user, or the name in the commit.
    pub author: Option<String>,
    /// When, in RFC 3339.
    pub date: String,
    /// Page on GitHub.
    pub url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCommit {
    oid: String,
    message_headline: String,
    committed_date: String,
    url: String,
    author: Option<Author>,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    user: Option<Login>,
}

#[derive(Deserialize)]
struct Login {
    login: String,
}

impl From<RawCommit> for CommitSummary {
    fn from(raw: RawCommit) -> Self {
        Self {
            id: raw.oid,
            title: raw.message_headline,
            author: raw
                .author
                .and_then(|author| author.user.map(|user| user.login).or(author.name)),
            date: raw.committed_date,
            url: raw.url,
        }
    }
}

/// One page of a GraphQL list.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Connection<T> {
    nodes: Vec<T>,
    page_info: PageInfo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

impl<T> From<Connection<T>> for Page<T, String> {
    fn from(connection: Connection<T>) -> Self {
        let info = connection.page_info;
        Self {
            items: connection.nodes,
            next: info.end_cursor.filter(|_| info.has_next_page),
        }
    }
}

#[derive(Deserialize)]
struct Answer<T> {
    data: T,
}

/// The signed-in GitHub account.
#[derive(Clone, Debug)]
pub struct GitHubAccount {
    /// Runs in a neutral folder, tied to no repository.
    pub(crate) github: GitHub,
}

impl Default for GitHubAccount {
    fn default() -> Self {
        Self::with_program(github::locate())
    }
}

impl GitHubAccount {
    /// The account of the installed `gh`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses a specific `gh` executable.
    pub fn with_program(program: PathBuf) -> Self {
        Self {
            github: GitHub {
                program,
                dir: env::temp_dir(),
                repository: None,
            },
        }
    }

    /// Everything that works on a project's repository, for any other one.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidName`] unless it is `owner/name`.
    pub fn repository(&self, full_name: &str) -> Result<GitHub> {
        check_full_name(full_name)?;
        Ok(GitHub {
            repository: Some(full_name.to_owned()),
            ..self.github.clone()
        })
    }

    /// The user's repositories and those of their organizations, most
    /// recently pushed first. With `search`, only the ones matching it.
    /// `after` is the cursor of the previous page.
    ///
    /// # Errors
    ///
    /// Fails if `gh` is missing or signed out.
    pub async fn repositories(
        &self,
        search: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<Page<RemoteRepository, String>> {
        let first = page_size(limit).min(MAX_PER_PAGE);
        if search.trim().is_empty() {
            #[derive(Deserialize)]
            struct Data {
                viewer: Viewer,
            }
            #[derive(Deserialize)]
            struct Viewer {
                repositories: Connection<RemoteRepository>,
            }
            let affiliations = "[OWNER, ORGANIZATION_MEMBER, COLLABORATOR]";
            let query = format!(
                "query($first: Int!, $after: String) {{ viewer {{ repositories(first: $first, \
                 after: $after, affiliations: {affiliations}, ownerAffiliations: {affiliations}, \
                 orderBy: {{field: PUSHED_AT, direction: DESC}}) {{ \
                 nodes {{ {REPOSITORY_FIELDS} }} pageInfo {{ hasNextPage endCursor }} }} }} }}"
            );
            let data: Data = self.github.graphql(&query, &[], Some(first), after).await?;
            return Ok(data.viewer.repositories.into());
        }

        #[derive(Deserialize)]
        struct Data {
            search: Connection<RemoteRepository>,
        }
        let scope = self.search_scope().await?;
        let search = format!("{} in:name,description fork:true {scope}", search.trim());
        let query = format!(
            "query($search: String!, $first: Int!, $after: String) {{ \
             search(query: $search, type: REPOSITORY, first: $first, after: $after) {{ \
             nodes {{ ... on Repository {{ {REPOSITORY_FIELDS} }} }} \
             pageInfo {{ hasNextPage endCursor }} }} }}"
        );
        let variables = [("search", search.as_str())];
        let data: Data = self
            .github
            .graphql(&query, &variables, Some(first), after)
            .await?;
        Ok(data.search.into())
    }

    /// Search qualifiers that limit results to the user's own places.
    async fn search_scope(&self) -> Result<String> {
        #[derive(Deserialize)]
        struct Data {
            viewer: Viewer,
        }
        #[derive(Deserialize)]
        struct Viewer {
            login: String,
            organizations: Nodes<Login>,
        }
        let query = "query($first: Int!) { viewer { login organizations(first: $first) { \
                     nodes { login } } } }";
        let data: Data = self
            .github
            .graphql(query, &[], Some(MAX_PER_PAGE), None)
            .await?;
        let mut scope = format!("user:{}", data.viewer.login);
        for organization in data.viewer.organizations.nodes {
            scope.push_str(" org:");
            scope.push_str(&organization.login);
        }
        Ok(scope)
    }

    /// Downloads a repository into a new folder inside `parent`, named after
    /// it.
    ///
    /// # Errors
    ///
    /// Fails if the folder already exists or the repository cannot be cloned.
    pub async fn clone_repository(&self, full_name: &str, parent: &Path) -> Result<Repository> {
        let name = check_full_name(full_name)?;
        // Taken first: cloning must never write into something that exists.
        let path = create_project_folder(parent, name)?;
        let args = [
            "repo".as_ref(),
            "clone".as_ref(),
            full_name.as_ref(),
            path.as_os_str(),
        ];
        let run = self.github.command::<_, &std::ffi::OsStr>(args);
        let cloned = self.github.execute(run.time_limit(CLONE_TIME_LIMIT)).await;
        if let Err(error) = cloned {
            // Only succeeds if nothing was written.
            let _ = std::fs::remove_dir(&path);
            return Err(error);
        }
        Repository::open(&path).await
    }
}

impl GitHub {
    /// Commits of the default branch, newest first. `after` is the cursor of
    /// the previous page.
    ///
    /// # Errors
    ///
    /// Fails if the repository cannot be read.
    pub async fn commits(
        &self,
        after: Option<&str>,
        limit: u32,
    ) -> Result<Page<CommitSummary, String>> {
        #[derive(Deserialize)]
        struct Data {
            repository: Found,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Found {
            default_branch_ref: Option<Branch>,
        }
        #[derive(Deserialize)]
        struct Branch {
            target: Target,
        }
        #[derive(Deserialize)]
        struct Target {
            history: Connection<CommitSummary>,
        }
        let full_name = self.full_name().await?;
        let (owner, name) = full_name
            .split_once('/')
            .ok_or_else(|| Error::InvalidName(full_name.clone()))?;
        let query = "query($owner: String!, $name: String!, $first: Int!, $after: String) { \
                     repository(owner: $owner, name: $name) { defaultBranchRef { target { \
                     ... on Commit { history(first: $first, after: $after) { nodes { oid \
                     messageHeadline committedDate url author { name user { login } } } \
                     pageInfo { hasNextPage endCursor } } } } } } }";
        let variables = [("owner", owner), ("name", name)];
        let first = page_size(limit).min(MAX_PER_PAGE);
        let data: Data = self.graphql(query, &variables, Some(first), after).await?;
        Ok(match data.repository.default_branch_ref {
            Some(branch) => branch.target.history.into(),
            // No commits yet.
            None => Page {
                items: Vec::new(),
                next: None,
            },
        })
    }

    /// Runs a query with the given text variables, and `$first` and `$after`
    /// when given.
    pub(crate) async fn graphql<T: DeserializeOwned>(
        &self,
        query: &str,
        variables: &[(&str, &str)],
        first: Option<u32>,
        after: Option<&str>,
    ) -> Result<T> {
        let mut fields = vec![format!("query={query}")];
        fields.extend(
            variables
                .iter()
                .map(|(name, value)| format!("{name}={value}")),
        );
        fields.extend(after.map(|after| format!("after={after}")));
        let first = first.map(|first| format!("first={first}"));
        let mut args = vec!["api", "graphql"];
        // `-F` types the number; `-f` sends text as it is, while `-F` would
        // read `@file` values.
        if let Some(first) = &first {
            args.extend(["-F", first.as_str()]);
        }
        for field in &fields {
            args.extend(["-f", field]);
        }
        let answer: Answer<T> = self.query(args).await?;
        Ok(answer.data)
    }
}

/// Returns the name part of `owner/name`.
fn check_full_name(full_name: &str) -> Result<&str> {
    check_repository_name(full_name)?;
    full_name
        .split_once('/')
        .map(|(_, name)| name)
        // `.` and `..` are not folder names.
        .filter(|name| !matches!(*name, "." | ".."))
        .ok_or_else(|| Error::InvalidName(full_name.to_owned()))
}
