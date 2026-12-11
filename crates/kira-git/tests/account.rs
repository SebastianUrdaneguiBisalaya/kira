//! Browsing repositories against a fake `gh`.

#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

use kira_git::{Error, Filter, GitHubAccount};

/// A folder with a shell script standing in for `gh`. The script runs in a
/// neutral folder, so it records into its own.
struct Fake {
    dir: PathBuf,
}

impl Fake {
    fn new(name: &str, script: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kira-account-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        let program = dir.join("gh");
        let text = format!(
            "#!/bin/sh\nhere=$(dirname \"$0\")\necho \"repo=$GH_REPO $*\" >> \"$here/args.txt\"\n{script}\n"
        );
        fs::write(&program, text).expect("script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
        Self { dir }
    }

    fn account(&self) -> GitHubAccount {
        GitHubAccount::with_program(self.dir.join("gh"))
    }

    fn args(&self) -> String {
        fs::read_to_string(self.dir.join("args.txt")).unwrap_or_default()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const REPOSITORY: &str = r#"{"nameWithOwner":"octo/app","description":"An app","url":"https://github.com/octo/app","homepageUrl":"","isPrivate":true,"isFork":false,"isArchived":false,"pushedAt":"2026-12-11T00:00:00Z","primaryLanguage":{"name":"Rust"},"defaultBranchRef":{"name":"main"},"repositoryTopics":{"nodes":[{"topic":{"name":"desktop"}}]},"issues":{"totalCount":2},"pullRequests":{"totalCount":1}}"#;

#[tokio::test]
async fn lists_repositories_page_by_page() {
    let script = format!(
        r#"echo '{{"data":{{"viewer":{{"repositories":{{"nodes":[{REPOSITORY}],"pageInfo":{{"hasNextPage":true,"endCursor":"abc"}}}}}}}}}}'"#
    );
    let fake = Fake::new("list", &script);
    let account = fake.account();

    let first = account.repositories("", None, 10).await.expect("lists");
    account
        .repositories("", first.next.as_deref(), 10)
        .await
        .expect("lists");

    let repository = &first.items[0];
    assert_eq!(repository.full_name, "octo/app");
    assert_eq!(repository.topics, ["desktop"]);
    assert_eq!(repository.homepage, None);
    assert_eq!(repository.language.as_deref(), Some("Rust"));
    assert_eq!(
        (repository.open_issues, repository.open_pull_requests),
        (2, 1)
    );
    assert_eq!(first.next.as_deref(), Some("abc"));
    assert!(fake.args().contains("first=10"));
    assert!(fake.args().contains("-f after=abc"));
}

#[tokio::test]
async fn searches_only_the_users_places() {
    let script = r#"
case "$*" in
  *organizations*) echo '{"data":{"viewer":{"login":"octo","organizations":{"nodes":[{"login":"acme"}]}}}}' ;;
  *) echo '{"data":{"search":{"nodes":[],"pageInfo":{"hasNextPage":false,"endCursor":null}}}}' ;;
esac
"#;
    let fake = Fake::new("search", script);

    let found = fake
        .account()
        .repositories(" @secret ", None, 0)
        .await
        .expect("searches");

    assert!(found.items.is_empty());
    assert!(
        fake.args()
            .contains("-f search=@secret in:name,description fork:true user:octo org:acme")
    );
}

#[tokio::test]
async fn targets_any_repository() {
    let fake = Fake::new("target", "echo '[]'");
    let github = fake.account().repository("acme/tool").expect("valid");

    github.issues(Filter::Open, None, 5).await.expect("lists");
    github.runs(None, 5).await.expect("lists");

    assert_eq!(github.full_name().await.expect("known"), "acme/tool");
    let args = fake.args();
    assert!(args.contains("repo=acme/tool issue list"), "{args}");
    assert!(args.contains("repo=acme/tool run list"), "{args}");
}

#[tokio::test]
async fn lists_commits() {
    let script = r#"echo '{"data":{"repository":{"defaultBranchRef":{"target":{"history":{"nodes":[{"oid":"abc","messageHeadline":"fix","committedDate":"d","url":"u","author":{"name":"Ada","user":null}}],"pageInfo":{"hasNextPage":false,"endCursor":"x"}}}}}}}'"#;
    let fake = Fake::new("commits", script);
    let github = fake.account().repository("acme/tool").expect("valid");

    let page = github.commits(None, 20).await.expect("lists");

    assert_eq!(page.items[0].author.as_deref(), Some("Ada"));
    assert_eq!(page.next, None);
    assert!(fake.args().contains("-f owner=acme -f name=tool"));
}

#[tokio::test]
async fn clones_into_a_new_folder_only() {
    // `$4` is the destination.
    let fake = Fake::new("clone", r#"git init --quiet "$4""#);
    let account = fake.account();

    let cloned = account
        .clone_repository("acme/tool", &fake.dir)
        .await
        .expect("clones");
    assert!(cloned.root().ends_with("tool"));

    fs::write(cloned.root().join("mine.txt"), "keep").expect("write");
    assert!(
        account
            .clone_repository("acme/tool", &fake.dir)
            .await
            .is_err()
    );
    assert!(cloned.root().join("mine.txt").exists());
}

#[tokio::test]
async fn a_failed_clone_leaves_nothing_behind() {
    let fake = Fake::new("failed", "echo 'not found' >&2; exit 1");

    let result = fake
        .account()
        .clone_repository("acme/gone", &fake.dir)
        .await;

    assert!(result.is_err());
    assert!(!fake.dir.join("gone").exists());
}

#[test]
fn rejects_names_that_are_not_owner_and_name() {
    let account = GitHubAccount::with_program("gh".into());
    for name in ["tool", "a/b/c", "-a/b", "a/..", "a/b c", ""] {
        assert!(matches!(
            account.repository(name),
            Err(Error::InvalidName(_))
        ));
    }
}
