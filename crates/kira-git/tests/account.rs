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

#[tokio::test]
async fn reads_the_profile() {
    let script = r#"echo '{"data":{"viewer":{"login":"octo","name":"","bio":"Builds things"}}}'"#;
    let fake = Fake::new("profile", script);

    let profile = fake.account().profile().await.expect("reads");

    assert_eq!(profile.login, "octo");
    assert_eq!(profile.name, None);
    assert_eq!(profile.bio.as_deref(), Some("Builds things"));
    assert!(
        fake.args().contains("api graphql -f query="),
        "{}",
        fake.args()
    );
}

#[tokio::test]
async fn reads_a_year_of_contributions_in_one_query() {
    let script = r#"echo '{"data":{"viewer":{"contributionsCollection":{"contributionCalendar":{"totalContributions":5,"weeks":[{"contributionDays":[{"date":"2025-12-07","contributionCount":0,"contributionLevel":"NONE"},{"date":"2025-12-08","contributionCount":4,"contributionLevel":"FOURTH_QUARTILE"}]},{"contributionDays":[{"date":"2025-12-14","contributionCount":1,"contributionLevel":"FIRST_QUARTILE"}]}]}}}}}'"#;
    let fake = Fake::new("contributions", script);

    let contributions = fake.account().contributions().await.expect("reads");

    assert_eq!(contributions.total, 5);
    let days: Vec<_> = contributions
        .days
        .iter()
        .map(|day| (day.date.as_str(), day.count, day.level))
        .collect();
    assert_eq!(
        days,
        [
            ("2025-12-07", 0, 0),
            ("2025-12-08", 4, 4),
            ("2025-12-14", 1, 1)
        ]
    );
    assert_eq!(fake.args().lines().count(), 1);
}

#[tokio::test]
async fn downloads_the_profile_picture_through_gh() {
    let script = r#"
case "$*" in
  "api graphql"*) echo '{"data":{"viewer":{"avatarUrl":"https://avatars.githubusercontent.com/u/1?s=256"}}}' ;;
  "api https://avatars.githubusercontent.com/u/1?s=256") printf 'PNGDATA' ;;
esac
"#;
    let fake = Fake::new("avatar", script);

    let bytes = fake.account().avatar().await.expect("downloads");

    assert_eq!(bytes, b"PNGDATA");
}

/// The picture found for an owner of this kind whose PNG picture is as wide as `width`, in octal.
async fn organization_picture(name: &str, kind: &str, width: &str) -> (Option<Vec<u8>>, usize) {
    let script = format!(
        r#"
case "$*" in
  "api graphql"*) echo '{{"data":{{"repositoryOwner":{{"__typename":"{kind}","avatarUrl":"https://avatars.githubusercontent.com/u/1?s=64"}}}}}}' ;;
  "api https://avatars.githubusercontent.com/u/1?s=64") printf '\211PNG\r\n\032\n\000\000\000\rIHDR\000\000{width}' ;;
esac
"#
    );
    let fake = Fake::new(name, &script);
    let picture = fake.account().organization_picture("acme").await;
    (picture.expect("reads"), fake.args().lines().count())
}

#[tokio::test]
async fn only_an_organization_with_its_own_picture_has_one() {
    let (uploaded, _) = organization_picture("org-picture", "Organization", r"\000\100").await;
    assert_eq!(uploaded.expect("has one").len(), 20);

    // 420 pixels, although 64 were asked for.
    let (generated, _) = organization_picture("org-drawn", "Organization", r"\001\244").await;
    assert_eq!(generated, None);

    // Not even downloaded.
    let personal = organization_picture("org-personal", "User", r"\000\100").await;
    assert_eq!(personal, (None, 1));
}

#[tokio::test]
async fn refuses_a_picture_from_anywhere_else() {
    let script = r#"echo '{"data":{"viewer":{"avatarUrl":"https://example.com/me.png"}}}'"#;
    let fake = Fake::new("avatar-elsewhere", script);

    let refused = fake.account().avatar().await;

    assert!(matches!(refused, Err(Error::Response(_))));
    assert_eq!(fake.args().lines().count(), 1);
}

#[tokio::test]
async fn needs_a_signed_in_gh() {
    let fake = Fake::new("profile-signed-out", "exit 4");

    assert!(matches!(
        fake.account().profile().await,
        Err(Error::NotSignedIn)
    ));
}
