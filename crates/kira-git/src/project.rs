//! Starting a project: its folder, its repository and its home on GitHub.
//!
//! Each step is separate and none uploads by itself, so the user can look at
//! [`Repository::upload_preview`] before anything leaves the machine.

use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{Error, GitHub, Repository, Result, run::Run};

/// Most files listed in a preview.
const MAX_PREVIEW: usize = 1000;
/// Uploading a large history takes a while.
const PUSH_TIME_LIMIT: Duration = Duration::from_secs(10 * 60);

/// Creates an empty folder called `name` inside `parent`.
///
/// # Errors
///
/// Fails if the name is not a plain folder name or the folder already exists.
pub fn create_project_folder(parent: &Path, name: &str) -> Result<PathBuf> {
    let mut parts = Path::new(name).components();
    if !matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(_)), None)
    ) {
        return Err(Error::InvalidName(name.to_owned()));
    }
    let path = parent.join(name);
    fs::create_dir(&path)?;
    Ok(path)
}

/// The files that committing and pushing everything would upload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct UploadPreview {
    /// Paths, leaving out what `.gitignore` excludes.
    pub files: Vec<String>,
    /// There are more than the ones listed.
    pub truncated: bool,
}

/// Who can see a repository on GitHub.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Visibility {
    /// Only the owner and invited people.
    #[default]
    Private,
    /// Anyone.
    Public,
}

/// A repository just created on GitHub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct NewRepository {
    /// Its page.
    pub url: String,
    /// What is left to type to upload the project, for who prefers a terminal.
    pub commands: Vec<String>,
}

impl Repository {
    /// Starts a repository in `dir` on the branch `main`. A folder that
    /// already is one is opened untouched.
    ///
    /// # Errors
    ///
    /// Fails if git is missing or cannot write to the folder.
    pub async fn init(dir: &Path) -> Result<Self> {
        if !dir.join(".git").exists() {
            Run::git(dir, ["init", "--initial-branch=main"])
                .run()
                .await?;
        }
        Self::open(dir).await
    }

    /// Lists what would be uploaded.
    ///
    /// # Errors
    ///
    /// Fails if git cannot read the repository.
    pub async fn upload_preview(&self) -> Result<UploadPreview> {
        let args = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ];
        let output = Run::git(&self.root, args).run().await?;
        let mut names = output
            .stdout
            .split(|&byte| byte == 0)
            .filter(|name| !name.is_empty());
        let files = names
            .by_ref()
            .take(MAX_PREVIEW)
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect();
        Ok(UploadPreview {
            files,
            truncated: output.truncated || names.next().is_some(),
        })
    }

    /// Uploads the current branch to `origin` and makes it track it. Never
    /// forces.
    ///
    /// # Errors
    ///
    /// Fails if there are no commits or no `origin`, or the remote rejects
    /// the push.
    pub async fn publish(&self) -> Result<()> {
        let branch = self.current_branch().await?;
        let refspec = format!("refs/heads/{branch}");
        let args = ["push", "--set-upstream", "origin", &refspec];
        Run::git(&self.root, args)
            .time_limit(PUSH_TIME_LIMIT)
            .run()
            .await?;
        Ok(())
    }

    /// The checked out branch, even before its first commit.
    async fn current_branch(&self) -> Result<String> {
        let args = ["symbolic-ref", "--short", "HEAD"];
        Ok(Run::git(&self.root, args).run().await?.line())
    }

    async fn has_origin(&self) -> Result<bool> {
        let args = ["remote", "get-url", "origin"];
        Ok(Run::git(&self.root, args).output().await?.success)
    }
}

impl GitHub {
    /// Creates an empty repository on GitHub. With `connect` it also becomes
    /// the local `origin`. Nothing is uploaded.
    ///
    /// `name` may be `name` or `organization/name`.
    ///
    /// # Errors
    ///
    /// Fails if the name is invalid or taken, there is already an `origin` to
    /// connect, or `gh` is missing or signed out.
    pub async fn create_repository(
        &self,
        name: &str,
        visibility: Visibility,
        connect: bool,
    ) -> Result<NewRepository> {
        check_repository_name(name)?;
        let repository = Repository {
            root: self.dir.clone(),
        };
        if connect && repository.has_origin().await? {
            return Err(Error::RemoteExists);
        }
        let mut args = vec!["repo", "create", name];
        args.push(match visibility {
            Visibility::Private => "--private",
            Visibility::Public => "--public",
        });
        if connect {
            args.extend(["--source=.", "--remote=origin"]);
        }
        let output = self.execute(self.command(args)).await?;
        let printed = output.line();
        let url = printed
            .split_whitespace()
            .find(|word| word.starts_with("https://"))
            .ok_or_else(|| Error::Response(printed.clone()))?
            .to_owned();

        let branch = repository.current_branch().await?;
        let push = format!("git push -u origin {branch}");
        let commands = if connect {
            vec![push]
        } else {
            vec![
                format!("git remote add origin {}", self.remote_url(&url).await),
                push,
            ]
        };
        Ok(NewRepository { url, commands })
    }

    /// Permanently deletes this project's repository on GitHub, with its
    /// issues and pull requests. Local files are not touched.
    ///
    /// `typed_name` is what the user typed to confirm: it must be the exact
    /// `owner/name`.
    ///
    /// # Errors
    ///
    /// [`Error::NameMismatch`] if the confirmation differs. Also fails if
    /// `gh` lacks the `delete_repo` permission, which the user grants with
    /// `gh auth refresh -s delete_repo`.
    pub async fn delete_repository(&self, typed_name: &str) -> Result<()> {
        let name = self.full_name().await?;
        if typed_name != name {
            return Err(Error::NameMismatch(name));
        }
        let args = ["repo", "delete", &name, "--yes"];
        self.execute(self.command(args)).await?;
        Ok(())
    }

    /// `owner/name` of this project's repository on GitHub.
    ///
    /// # Errors
    ///
    /// Fails if the project is not on GitHub or `gh` is missing or signed out.
    pub async fn full_name(&self) -> Result<String> {
        if let Some(name) = &self.repository {
            return Ok(name.clone());
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct View {
            name_with_owner: String,
        }
        let view: View = self.query(["repo", "view", "--json=nameWithOwner"]).await?;
        Ok(view.name_with_owner)
    }

    /// The address to clone with, following the protocol chosen in `gh`.
    async fn remote_url(&self, page: &str) -> String {
        let run = self.command(["config", "get", "git_protocol"]);
        let ssh = self
            .execute(run)
            .await
            .is_ok_and(|output| output.line() == "ssh");
        match page
            .strip_prefix("https://")
            .and_then(|rest| rest.split_once('/'))
        {
            Some((host, path)) if ssh => format!("git@{host}:{path}.git"),
            _ => format!("{page}.git"),
        }
    }
}

pub(crate) fn check_repository_name(name: &str) -> Result<()> {
    let valid_part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    };
    if name.split('/').count() <= 2 && name.split('/').all(valid_part) {
        Ok(())
    } else {
        Err(Error::InvalidName(name.to_owned()))
    }
}
