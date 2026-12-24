//! GitHub queries against a fake `gh`, never the real one or an account.

#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

use kira_git::{
    Error, Filter, GitHub, ItemKind, MergeMethod, NewPullRequest, Repository, Rerun, RunState,
    Visibility,
};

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

/// Records what it was asked and what it received.
const RECORDS: &str = r#"
echo "$@" >> args.txt
case "$*" in *--body-file=-*) cat >> input.txt ;; esac
case "$*" in "issue create"*) echo "https://github.com/o/r/issues/42" ;; esac
"#;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn read(fake: &Fake, file: &str) -> String {
    fs::read_to_string(fake.dir.join(file)).unwrap_or_default()
}

#[tokio::test]
async fn merges_only_the_reviewed_commit_without_bypassing_anything() {
    let fake = Fake::new("merge", RECORDS);

    fake.github()
        .await
        .merge(7, MergeMethod::Squash, COMMIT)
        .await
        .expect("merges");

    assert_eq!(
        read(&fake, "args.txt").trim(),
        format!("pr merge 7 --squash --match-head-commit={COMMIT}")
    );
}

#[tokio::test]
async fn does_not_merge_without_a_reviewed_commit() {
    let fake = Fake::new("unreviewed", RECORDS);
    let github = fake.github().await;

    for commit in ["", "main", "--admin"] {
        assert!(matches!(
            github.merge(7, MergeMethod::Merge, commit).await,
            Err(Error::InvalidCommit(_))
        ));
    }
    assert_eq!(read(&fake, "args.txt"), "");
}

#[tokio::test]
async fn explains_a_refused_merge() {
    let fake = Fake::new("refused", "echo 'Head branch was modified' >&2; exit 1");

    let error = fake
        .github()
        .await
        .merge(7, MergeMethod::Rebase, COMMIT)
        .await
        .expect_err("refused");

    assert_eq!(error.to_string(), "Head branch was modified");
}

#[tokio::test]
async fn creates_and_changes_issues() {
    let fake = Fake::new("issues", RECORDS);
    let github = fake.github().await;

    let number = github
        .create_issue("--title with dashes", "description\n")
        .await
        .expect("creates");
    github
        .edit_issue(number, Some("new"), None)
        .await
        .expect("edits");
    github
        .comment(ItemKind::PullRequest, 3, "looks good")
        .await
        .expect("comments");
    github.close(ItemKind::Issue, number).await.expect("closes");
    github
        .reopen(ItemKind::Issue, number)
        .await
        .expect("reopens");

    assert_eq!(number, 42);
    assert_eq!(
        read(&fake, "args.txt").lines().collect::<Vec<_>>(),
        [
            "issue create --title=--title with dashes --body-file=-",
            "issue edit 42 --title=new",
            "pr comment 3 --body-file=-",
            "issue close 42",
            "issue reopen 42",
        ]
    );
    assert_eq!(read(&fake, "input.txt"), "description\nlooks good");
}

fn new_pull_request(head: &str, draft: bool) -> NewPullRequest {
    NewPullRequest {
        head: head.to_owned(),
        base: "main".to_owned(),
        title: "feat: x".to_owned(),
        body: "text\n".to_owned(),
        draft,
    }
}

#[tokio::test]
async fn creates_a_pull_request_for_a_branch() {
    let script = format!(
        "{RECORDS}\ncase \"$*\" in \"pr create\"*) echo https://github.com/o/r/pull/9 ;; esac"
    );
    let fake = Fake::new("create-pr", &script);
    let github = fake.github().await;

    let number = github
        .create_pull_request(&new_pull_request("feat/x", false))
        .await
        .expect("creates");
    github
        .create_pull_request(&new_pull_request("feat/y", true))
        .await
        .expect("creates");

    assert_eq!(number, 9);
    assert_eq!(
        read(&fake, "args.txt").lines().collect::<Vec<_>>(),
        [
            "pr create --title=feat: x --head=feat/x --base=main --body-file=-",
            "pr create --title=feat: x --head=feat/y --base=main --body-file=- --draft",
        ]
    );
    assert_eq!(read(&fake, "input.txt"), "text\ntext\n");
}

#[tokio::test]
async fn does_not_create_a_pull_request_from_bad_input() {
    let fake = Fake::new("bad-pr", RECORDS);
    let github = fake.github().await;

    for head in ["", "--web"] {
        assert!(matches!(
            github
                .create_pull_request(&new_pull_request(head, false))
                .await,
            Err(Error::InvalidBranchName(_))
        ));
    }
    let untitled = NewPullRequest {
        title: " ".to_owned(),
        ..new_pull_request("feat/x", false)
    };
    assert!(matches!(
        github.create_pull_request(&untitled).await,
        Err(Error::EmptyText)
    ));
    assert_eq!(read(&fake, "args.txt"), "");
}

#[tokio::test]
async fn explains_an_unpushed_branch() {
    let fake = Fake::new(
        "unpushed",
        "echo 'Head sha can'\"'\"'t be blank, Head ref must be a branch' >&2; exit 1",
    );

    let error = fake
        .github()
        .await
        .create_pull_request(&new_pull_request("feat/local", false))
        .await
        .expect_err("refused");

    assert!(error.to_string().contains("Head ref must be a branch"));
}

#[tokio::test]
async fn rejects_empty_text_before_calling_gh() {
    let fake = Fake::new("empty", RECORDS);
    let github = fake.github().await;

    assert!(matches!(
        github.create_issue("  ", "body").await,
        Err(Error::EmptyText)
    ));
    assert!(matches!(
        github.comment(ItemKind::Issue, 1, "").await,
        Err(Error::EmptyText)
    ));
    assert_eq!(read(&fake, "args.txt"), "");
}

#[tokio::test]
async fn lists_runs() {
    let script = r#"
echo "$@" >> args.txt
echo '[{"databaseId":7,"displayTitle":"t","workflowName":"CI","headBranch":"main","event":"push","status":"completed","conclusion":"success","startedAt":"s","updatedAt":"u","url":"u"}]'
"#;
    let fake = Fake::new("runs", script);

    let page = fake.github().await.runs(None, 10).await.expect("lists");

    assert_eq!(page.items[0].state, RunState::Passed);
    assert_eq!(page.next, None);
    let args = read(&fake, "args.txt");
    assert!(args.starts_with("run list --limit=11 --json="), "{args}");
}

#[tokio::test]
async fn keeps_the_end_of_a_long_log() {
    // About 600 KB of noise followed by the reason.
    let script = r#"
i=0
while [ $i -lt 6000 ]; do printf '%0100d\n' $i; i=$((i+1)); done
echo 'error: the reason'
"#;
    let fake = Fake::new("log", script);

    let log = fake.github().await.failed_log(7).await.expect("reads");

    assert!(log.truncated);
    assert!(log.text.len() <= 256 * 1024);
    assert!(log.text.ends_with("error: the reason\n"));
}

#[tokio::test]
async fn reruns_and_cancels() {
    let fake = Fake::new("rerun", RECORDS);
    let github = fake.github().await;

    github.rerun(7, Rerun::All).await.expect("reruns");
    github.rerun(7, Rerun::Failed).await.expect("reruns");
    github.cancel_run(8).await.expect("cancels");

    assert_eq!(
        read(&fake, "args.txt").lines().collect::<Vec<_>>(),
        ["run rerun 7", "run rerun 7 --failed", "run cancel 8"]
    );
}

/// Answers like `gh repo create` and records the arguments.
const CREATES: &str = r#"
echo "$@" >> args.txt
case "$1" in
  repo) echo "https://github.com/octo/app" ;;
  config) echo ssh ;;
esac
"#;

#[tokio::test]
async fn creates_a_private_repository_and_connects_it() {
    let fake = Fake::new("create", CREATES);

    let created = fake
        .github()
        .await
        .create_repository("app", Visibility::default(), true)
        .await
        .expect("creates");

    assert_eq!(created.url, "https://github.com/octo/app");
    let [push] = created.commands.as_slice() else {
        panic!("{:?}", created.commands);
    };
    assert!(push.starts_with("git push -u origin "), "{push}");
    assert_eq!(
        read(&fake, "args.txt").trim(),
        "repo create app --private --source=. --remote=origin"
    );
}

#[tokio::test]
async fn gives_the_commands_to_connect_by_hand() {
    let fake = Fake::new("by-hand", CREATES);

    let created = fake
        .github()
        .await
        .create_repository("octo/app", Visibility::Public, false)
        .await
        .expect("creates");

    assert_eq!(
        created.commands[0],
        "git remote add origin git@github.com:octo/app.git"
    );
    assert!(read(&fake, "args.txt").starts_with("repo create octo/app --public\n"));
}

#[tokio::test]
async fn refuses_bad_names_and_never_replaces_a_remote() {
    let fake = Fake::new("refuses", CREATES);
    let github = fake.github().await;

    for name in ["", "-x", "a b", "a/b/c", "--public"] {
        assert!(matches!(
            github
                .create_repository(name, Visibility::Private, true)
                .await,
            Err(Error::InvalidName(_))
        ));
    }
    let status = Command::new("git")
        .args(["remote", "add", "origin", "https://example.com/x.git"])
        .current_dir(&fake.dir)
        .status()
        .expect("git runs");
    assert!(status.success());
    assert!(matches!(
        github
            .create_repository("app", Visibility::Private, true)
            .await,
        Err(Error::RemoteExists)
    ));
    assert_eq!(read(&fake, "args.txt"), "");
}

/// A project whose repository is `octo/app`.
const DELETES: &str = r#"
echo "$@" >> args.txt
case "$2" in view) echo '{"nameWithOwner":"octo/app"}' ;; esac
"#;

#[tokio::test]
async fn deletes_only_when_the_exact_name_is_typed() {
    let fake = Fake::new("delete", DELETES);
    let github = fake.github().await;

    for typed in ["", "app", "Octo/App", "octo/app ", "other/app"] {
        assert!(matches!(
            github.delete_repository(typed).await,
            Err(Error::NameMismatch(name)) if name == "octo/app"
        ));
    }
    assert!(!read(&fake, "args.txt").contains("delete"));

    github.delete_repository("octo/app").await.expect("deletes");

    assert!(read(&fake, "args.txt").ends_with("repo delete octo/app --yes\n"));
    assert!(fake.dir.join(".git").exists());
}

#[tokio::test]
async fn prepares_work_on_an_open_issue() {
    let script = r#"
case "$*" in
  "issue view 49"*) echo '{"number":49,"title":"feat(sessions): start from an issue","state":"OPEN","author":null,"labels":[],"updatedAt":"u","url":"https://github.com/o/r/issues/49","body":"Text","comments":[]}' ;;
  "issue view 50"*) echo '{"number":50,"title":"t","state":"CLOSED","author":null,"labels":[],"updatedAt":"u","url":"u","body":"","comments":[]}' ;;
  "repo view --json=defaultBranchRef") echo '{"defaultBranchRef":{"name":"trunk"}}' ;;
esac
"#;
    let fake = Fake::new("issue-work", script);
    let github = fake.github().await;

    let work = github.issue_work(49).await.expect("prepares");

    assert_eq!(work.branch, "feat/49-start-issue");
    assert_eq!(work.base, "trunk");
    assert_eq!(
        work.first_message,
        "# feat(sessions): start from an issue (#49)\n\nhttps://github.com/o/r/issues/49\n\nText"
    );
    assert!(matches!(
        github.issue_work(50).await,
        Err(Error::IssueClosed(50))
    ));
}

#[tokio::test]
async fn notices_finished_checks_of_my_pull_requests() {
    // The checks of pull request 4 finish between the first and second look.
    let script = r#"
pr() { printf '[{"number":4,"title":"t","state":"OPEN","author":{"login":"me"},"labels":[],"updatedAt":"u","url":"u","isDraft":false,"headRefName":"feat/4-x","baseRefName":"main","headRefOid":"abc","statusCheckRollup":[{"name":"ci","conclusion":"%s"}]}]' "$1"; }
case "$*" in
  "issue list"*) echo '[]' ;;
  *--author=@me*) if [ -f looked ]; then pr FAILURE; else touch looked; pr ""; fi ;;
  "pr list"*) echo '[]' ;;
esac
"#;
    let fake = Fake::new("checks", script);
    let github = fake.github().await;
    let mut seen = kira_git::Seen::default();

    assert!(github.news(&mut seen).await.expect("looks").is_empty());
    let news = github.news(&mut seen).await.expect("looks");
    assert!(github.news(&mut seen).await.expect("looks").is_empty());

    assert_eq!(news.finished_checks.len(), 1);
    assert_eq!(news.finished_checks[0].pull_request.issue.number, 4);
    assert!(!news.finished_checks[0].passed);
}

const PULL_REQUEST: &str = r#"{"number":7,"title":"t","state":"OPEN","author":{"login":"a"},"labels":[],"updatedAt":"u","url":"u","isDraft":false,"headRefName":"feat/x","baseRefName":"main","headRefOid":"abc"}"#;

#[tokio::test]
async fn finds_the_pull_request_of_a_branch_asking_for_one() {
    let script = format!("echo \"$@\" >> args.txt\necho '[{PULL_REQUEST}]'");
    let fake = Fake::new("by-branch", &script);

    let found = fake
        .github()
        .await
        .pull_request_of_branch("feat/x")
        .await
        .expect("finds")
        .expect("there is one");

    assert_eq!((found.issue.number, found.head_commit.as_str()), (7, "abc"));
    let args = read(&fake, "args.txt");
    assert!(
        args.starts_with("pr list --state=all --limit=1 --head=feat/x --json="),
        "{args}"
    );
}

#[tokio::test]
async fn finds_nothing_for_a_branch_without_a_pull_request() {
    let fake = Fake::new("no-pr", "echo '[]'");

    let found = fake
        .github()
        .await
        .pull_request_of_branch("feat/y")
        .await
        .expect("finds");

    assert_eq!(found, None);
}

#[tokio::test]
async fn does_not_read_a_branch_as_an_option() {
    let fake = Fake::new("option", "echo \"$@\" >> args.txt; echo '[]'");
    let github = fake.github().await;

    for branch in ["", "--state=merged", "-x"] {
        assert!(matches!(
            github.pull_request_of_branch(branch).await,
            Err(Error::InvalidBranchName(_))
        ));
    }
    assert_eq!(read(&fake, "args.txt"), "");
}

/// A pull request with every kind of feedback. `$*` tells the calls apart.
const FEEDBACK: &str = r#"
echo "$@" >> args.txt
person='"author":{"__typename":"User","login":"ana"},"isMinimized":false'
case "$*" in
  "api graphql"*) cat <<JSON
{"data":{"repository":{"pullRequest":{
  "commits":{"nodes":[{"commit":{"statusCheckRollup":{"contexts":{"nodes":[
    {"name":"test","conclusion":"FAILURE","detailsUrl":"https://github.com/o/r/actions/runs/1/job/22"},
    {"name":"expired","conclusion":"TIMED_OUT","detailsUrl":"https://github.com/o/r/actions/runs/1/job/33"},
    {"name":"lint","conclusion":"SUCCESS","detailsUrl":"https://github.com/o/r/actions/runs/1/job/44"},
    {"name":"slow","conclusion":null,"detailsUrl":"https://github.com/o/r/actions/runs/1/job/55"},
    {"context":"deploy","state":"ERROR","targetUrl":"https://ci.example.com/1"}
  ]}}}}]},
  "comments":{"totalCount":3,"nodes":[
    {$person,"body":"second","createdAt":"2026-12-11T02:00:00Z"},
    {"author":{"__typename":"Bot","login":"vercel"},"isMinimized":false,"body":"third","createdAt":"2026-12-11T03:00:00Z"},
    {"author":null,"isMinimized":true,"body":"spam","createdAt":"2026-12-11T04:00:00Z"}
  ]},
  "reviews":{"totalCount":2,"nodes":[
    {$person,"body":"first","createdAt":"2026-12-11T01:00:00Z"},
    {$person,"body":"","createdAt":"2026-12-11T05:00:00Z"}
  ]},
  "reviewThreads":{"totalCount":3,"nodes":[
    {"isResolved":false,"isOutdated":false,"path":"a.rs","line":4,"originalLine":3,
     "comments":{"totalCount":1,"nodes":[{$person,"body":"rename it","createdAt":"x"}]}},
    {"isResolved":false,"isOutdated":true,"path":"b.rs","line":null,"originalLine":9,
     "comments":{"totalCount":1,"nodes":[{$person,"body":"why?","createdAt":"x"}]}},
    {"isResolved":true,"isOutdated":false,"path":"c.rs","line":1,"originalLine":1,
     "comments":{"totalCount":1,"nodes":[{$person,"body":"done","createdAt":"x"}]}}
  ]}
}}}}
JSON
  ;;
  *--job=22*) printf 'test\tRun\t2026-12-11T04:45:18.1234567Z assertion failed\n' ;;
  *) echo 'log not found' >&2; exit 1 ;;
esac
"#;

#[tokio::test]
async fn reads_what_a_pull_request_asks_to_fix() {
    let fake = Fake::new("feedback", FEEDBACK);

    let feedback = fake.github().await.feedback(7).await.expect("reads");

    let failures: Vec<_> = feedback
        .failures
        .iter()
        .map(|f| (f.name.as_str(), f.log.as_ref().map(|log| log.text.as_str())))
        .collect();
    assert_eq!(
        failures,
        [
            ("test", Some("# Run\nassertion failed\n")),
            ("expired", None),
            ("deploy", None),
        ]
    );
    let comments: Vec<_> = feedback
        .comments
        .iter()
        .map(|c| (c.body.as_str(), c.bot))
        .collect();
    assert_eq!(
        comments,
        [("first", false), ("second", false), ("third", true)]
    );
    let threads: Vec<_> = feedback
        .threads
        .iter()
        .map(|t| (t.path.as_str(), t.line, t.outdated))
        .collect();
    assert_eq!(threads, [("a.rs", Some(4), false), ("b.rs", Some(9), true)]);
    assert!(!feedback.truncated);
    let args = read(&fake, "args.txt");
    assert!(
        args.contains("-F owner={owner} -F name={repo} -F number=7 -f query="),
        "{args}"
    );
    assert!(!args.contains("--job=44"), "{args}");
}
