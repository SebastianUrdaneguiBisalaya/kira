//! GitHub queries against a fake `gh`, never the real one or an account.

#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

use kira_git::{Error, Filter, GitHub, Repository};

/// A repository next to a shell script standing in for `gh`.
struct Fake {
    dir: PathBuf,
}

impl Fake {
    fn new(name: &str, script: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kira-gh-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        let status = Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&dir)
            .status()
            .expect("git runs");
        assert!(status.success());
        let program = dir.join("gh");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).expect("script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
        Self { dir }
    }

    async fn github(&self) -> GitHub {
        let repository = Repository::open(&self.dir).await.expect("opens");
        GitHub::with_program(&repository, self.dir.join("gh"))
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn pages_issues() {
    // Three issues exist; `gh` returns as many as asked for.
    let script = r#"
echo "$@" >> args.txt
issue() { printf '{"number":%s,"title":"t","state":"OPEN","author":{"login":"a"},"labels":[],"updatedAt":"u","url":"u"}' "$1"; }
case "$*" in
  *--limit=3*) echo "[$(issue 3),$(issue 2),$(issue 1)]" ;;
  *--limit=5*) echo "[$(issue 3),$(issue 2),$(issue 1)]" ;;
esac
"#;
    let fake = Fake::new("pages", script);
    let github = fake.github().await;

    let first = github.issues(Filter::Open, None, 2).await.expect("lists");
    let second = github
        .issues(Filter::Open, first.next, 2)
        .await
        .expect("lists");

    let numbers = |items: &[kira_git::Issue]| items.iter().map(|i| i.number).collect::<Vec<_>>();
    assert_eq!(numbers(&first.items), [3, 2]);
    assert_eq!(first.next, Some(2));
    assert_eq!(numbers(&second.items), [1]);
    assert_eq!(second.next, None);
    let args = fs::read_to_string(fake.dir.join("args.txt")).expect("args");
    assert!(
        args.starts_with("issue list --state=open --limit=3 --json="),
        "{args}"
    );
}

#[tokio::test]
async fn reports_a_signed_out_gh() {
    let fake = Fake::new("signed-out", "echo 'run gh auth login' >&2; exit 4");
    let github = fake.github().await;

    assert!(matches!(
        github.pull_requests(Filter::All, None, 10).await,
        Err(Error::NotSignedIn)
    ));
    assert!(matches!(github.check().await, Err(Error::NotSignedIn)));
}

#[tokio::test]
async fn reports_a_missing_gh() {
    let fake = Fake::new("missing", "");
    let repository = Repository::open(&fake.dir).await.expect("opens");
    let github = GitHub::with_program(&repository, fake.dir.join("nowhere"));

    assert!(matches!(
        github.check().await,
        Err(Error::NotInstalled("gh"))
    ));
}

#[tokio::test]
async fn passes_on_why_gh_failed() {
    let fake = Fake::new("failed", "echo 'no git remotes found' >&2; exit 1");

    let error = fake.github().await.issue(1).await.expect_err("fails");

    assert_eq!(error.to_string(), "no git remotes found");
}
