//! Git operations against temporary repositories.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

use kira_git::{ChangeKind, Error, FileChange, Removal, Repository, Selection};

/// A throwaway folder holding a repository, deleted on drop.
struct Temp {
    base: PathBuf,
}

impl Temp {
    /// A repository with no commits.
    fn empty() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!("kira-git-{}-{number}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("repo")).expect("folder");
        let temp = Self { base };
        temp.git(&["init", "--quiet", "--initial-branch=main"]);
        temp.git(&["config", "user.name", "Test"]);
        temp.git(&["config", "user.email", "test@example.com"]);
        temp.git(&["config", "commit.gpgsign", "false"]);
        temp.git(&["config", "core.hooksPath", "hooks-disabled"]);
        temp
    }

    /// A repository with `a.txt` committed.
    fn new() -> Self {
        let temp = Self::empty();
        temp.write("a.txt", "one\ntwo\n");
        temp.git(&["add", "--all"]);
        temp.git(&["commit", "--quiet", "--message=first"]);
        temp
    }

    fn root(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn write(&self, path: &str, contents: &str) {
        fs::write(self.root().join(path), contents).expect("write");
    }

    fn git(&self, args: &[&str]) {
        git_in(&self.root(), args);
    }

    async fn open(&self) -> Repository {
        Repository::open(&self.root()).await.expect("opens")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn git_in(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

async fn changes(repository: &Repository) -> Vec<FileChange> {
    repository.status().await.expect("status").changes
}

fn find<'a>(changes: &'a [FileChange], path: &str) -> &'a FileChange {
    changes
        .iter()
        .find(|change| change.path == path)
        .unwrap_or_else(|| panic!("{path} in {changes:?}"))
}

#[tokio::test]
async fn reports_the_branch_and_line_counts() {
    let temp = Temp::new();
    temp.write("a.txt", "one\nchanged\nthree\n");
    temp.write("new file.txt", "x\ny");
    let repository = temp.open().await;

    let status = repository.status().await.expect("status");

    assert_eq!(status.branch.as_deref(), Some("main"));
    let modified = find(&status.changes, "a.txt");
    assert_eq!(modified.kind, ChangeKind::Modified);
    assert_eq!((modified.added, modified.removed), (Some(2), Some(1)));
    let new = find(&status.changes, "new file.txt");
    assert_eq!(new.kind, ChangeKind::Untracked);
    assert_eq!((new.added, new.removed), (Some(2), Some(0)));
}

#[tokio::test]
async fn reports_renames_and_deletions() {
    let temp = Temp::new();
    temp.write("b.txt", "bee\n");
    temp.git(&["add", "--all"]);
    temp.git(&["commit", "--quiet", "--message=second"]);
    temp.git(&["mv", "a.txt", "moved.txt"]);
    fs::remove_file(temp.root().join("b.txt")).expect("remove");

    let changes = changes(&temp.open().await).await;

    let moved = find(&changes, "moved.txt");
    assert_eq!(moved.kind, ChangeKind::Renamed);
    assert_eq!(moved.old_path.as_deref(), Some("a.txt"));
    assert_eq!(find(&changes, "b.txt").kind, ChangeKind::Deleted);
}

#[tokio::test]
async fn diffs_tracked_and_new_files() {
    let temp = Temp::new();
    temp.write("a.txt", "one\nchanged\n");
    temp.write("new.txt", "fresh\n");
    let repository = temp.open().await;
    let changes = changes(&repository).await;

    let tracked = repository
        .diff(find(&changes, "a.txt"))
        .await
        .expect("diff");
    let new = repository
        .diff(find(&changes, "new.txt"))
        .await
        .expect("diff");

    assert!(tracked.text.contains("-two\n+changed"), "{}", tracked.text);
    assert!(new.text.contains("+fresh"), "{}", new.text);
}

#[tokio::test]
async fn refuses_paths_outside_the_repository() {
    let temp = Temp::new();
    let repository = temp.open().await;
    for path in ["../secret", "/etc/hosts", ""] {
        let change = FileChange {
            path: path.into(),
            old_path: None,
            kind: ChangeKind::Untracked,
            added: None,
            removed: None,
        };
        assert!(matches!(
            repository.diff(&change).await,
            Err(Error::InvalidPath(_))
        ));
    }
}

#[tokio::test]
async fn commits_only_the_selected_files() {
    let temp = Temp::new();
    temp.write("staged.txt", "not selected\n");
    temp.git(&["add", "staged.txt"]);
    temp.write("[1].txt", "selected\n");
    fs::remove_file(temp.root().join("a.txt")).expect("remove");
    let repository = temp.open().await;

    let files = Selection::Files(vec!["[1].txt".into(), "a.txt".into()]);
    repository.commit("pick", &files).await.expect("commits");

    let left = changes(&repository).await;
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].path, "staged.txt");
}

#[tokio::test]
async fn commits_a_rename_and_an_already_staged_deletion() {
    let temp = Temp::new();
    temp.git(&["mv", "a.txt", "moved.txt"]);
    let repository = temp.open().await;

    let files = Selection::Files(vec!["a.txt".into(), "moved.txt".into()]);
    repository.commit("move", &files).await.expect("commits");

    assert!(changes(&repository).await.is_empty());
}

#[tokio::test]
async fn commits_everything_even_the_first_time() {
    let temp = Temp::empty();
    temp.write("a.txt", "one\n");
    let repository = temp.open().await;
    assert_eq!(changes(&repository).await.len(), 1);

    let id = repository
        .commit("first", &Selection::All)
        .await
        .expect("commits");

    assert!(!id.is_empty());
    assert!(changes(&repository).await.is_empty());
}

#[tokio::test]
async fn an_empty_selection_commits_nothing() {
    let temp = Temp::new();
    temp.write("a.txt", "changed\n");
    temp.git(&["add", "--all"]);
    let repository = temp.open().await;

    let result = repository.commit("no", &Selection::Files(Vec::new())).await;

    assert!(matches!(result, Err(Error::NothingToCommit)));
    assert_eq!(changes(&repository).await.len(), 1);
}

#[tokio::test]
async fn creates_branches_keeping_changes() {
    let temp = Temp::new();
    temp.write("a.txt", "changed\n");
    let repository = temp.open().await;

    repository.create_branch("feat/x").await.expect("creates");

    let status = repository.status().await.expect("status");
    assert_eq!(status.branch.as_deref(), Some("feat/x"));
    assert_eq!(status.changes.len(), 1);
    let branches = repository.branches().await.expect("branches");
    assert_eq!(branches.len(), 2);
    assert!(branches.iter().any(|b| b.name == "feat/x" && b.current));
    for bad in ["-f", "a b", "x..y", ""] {
        assert!(matches!(
            repository.create_branch(bad).await,
            Err(Error::InvalidBranchName(_))
        ));
    }
}

impl Temp {
    /// Publishes the branch to a bare repository next to the working one.
    fn with_remote(&self) -> PathBuf {
        let remote = self.base.join("remote.git");
        fs::create_dir_all(&remote).expect("folder");
        git_in(&remote, &["init", "--quiet", "--bare"]);
        let url = remote.to_str().expect("utf-8");
        self.git(&["remote", "add", "origin", url]);
        self.git(&["push", "--quiet", "--set-upstream", "origin", "main"]);
        remote
    }
}

#[tokio::test]
async fn reports_no_upstream_before_the_first_publish() {
    let temp = Temp::new();

    let status = temp.open().await.status().await.expect("status");

    assert!(status.has_commits);
    assert_eq!(status.upstream, None);
    assert_eq!((status.ahead, status.behind), (0, 0));
}

#[tokio::test]
async fn reports_a_branch_without_commits() {
    let temp = Temp::empty();

    let status = temp.open().await.status().await.expect("status");

    assert!(!status.has_commits);
    assert_eq!(status.upstream, None);
}

#[tokio::test]
async fn counts_the_commits_ahead_of_the_upstream() {
    let temp = Temp::new();
    temp.with_remote();
    let repository = temp.open().await;
    let synced = repository.status().await.expect("status");
    assert_eq!(synced.upstream.as_deref(), Some("origin/main"));
    assert_eq!((synced.ahead, synced.behind), (0, 0));

    temp.write("b.txt", "new");
    repository
        .commit("second", &Selection::All)
        .await
        .expect("commits");

    let status = repository.status().await.expect("status");
    assert_eq!((status.ahead, status.behind), (1, 0));
}

#[tokio::test]
async fn counts_the_commits_behind_the_upstream() {
    let temp = Temp::new();
    let remote = temp.with_remote();
    // Someone else pushes a commit.
    let other = temp.base.join("other");
    let url = remote.to_str().expect("utf-8");
    git_in(&temp.base, &["clone", "--quiet", url, "other"]);
    fs::write(other.join("c.txt"), "theirs").expect("write");
    for args in [
        &["config", "user.name", "Other"][..],
        &["config", "user.email", "other@example.com"],
        &["config", "commit.gpgsign", "false"],
        &["add", "--all"],
        &["commit", "--quiet", "--message=theirs"],
        &["push", "--quiet"],
    ] {
        git_in(&other, args);
    }
    temp.git(&["fetch", "--quiet"]);
    temp.write("b.txt", "mine");
    let repository = temp.open().await;
    repository
        .commit("mine", &Selection::All)
        .await
        .expect("commits");

    let status = repository.status().await.expect("status");

    assert_eq!((status.ahead, status.behind), (1, 1));
}

#[tokio::test]
async fn publishing_sets_the_upstream_and_never_forces() {
    let temp = Temp::new();
    let remote = temp.base.join("remote.git");
    fs::create_dir_all(&remote).expect("folder");
    git_in(&remote, &["init", "--quiet", "--bare"]);
    temp.git(&["remote", "add", "origin", remote.to_str().expect("utf-8")]);
    let repository = temp.open().await;

    repository.publish().await.expect("publishes");

    let status = repository.status().await.expect("status");
    assert_eq!(status.upstream.as_deref(), Some("origin/main"));
    assert_eq!((status.ahead, status.behind), (0, 0));
}

#[tokio::test]
async fn creates_lists_and_removes_worktrees() {
    let temp = Temp::new();
    let repository = temp.open().await;
    let path = temp.base.join("tree");

    let tree = repository
        .add_worktree(&path, "task")
        .await
        .expect("creates");
    let listed = repository.worktrees().await.expect("lists");

    assert_eq!(listed.len(), 2);
    assert!(listed[0].main);
    assert_eq!(listed[1].branch.as_deref(), Some("task"));
    assert!(tree.root().join("a.txt").exists());

    repository
        .remove_worktree(&path, Removal::Safe)
        .await
        .expect("removes");
    assert!(!path.exists());
    // The branch stays.
    assert_eq!(repository.branches().await.expect("branches").len(), 2);
}

#[tokio::test]
async fn deletes_only_branches_without_commits_of_their_own() {
    let temp = Temp::new();
    let repository = temp.open().await;
    temp.git(&["branch", "empty"]);
    temp.git(&["switch", "--quiet", "--create", "work"]);
    temp.git(&["commit", "--quiet", "--allow-empty", "--message=work"]);
    temp.git(&["switch", "--quiet", "-"]);

    let empty = repository.delete_merged_branch("empty").await;
    empty.expect("deletes");
    assert!(repository.delete_merged_branch("work").await.is_err());
    let branches = repository.branches().await.expect("branches");
    assert!(branches.iter().any(|branch| branch.name == "work"));
    assert!(branches.iter().all(|branch| branch.name != "empty"));
}

#[tokio::test]
async fn keeps_a_worktree_with_uncommitted_work_until_confirmed() {
    let temp = Temp::new();
    // Even if the user hides untracked files from `git status`.
    temp.git(&["config", "status.showUntrackedFiles", "no"]);
    let repository = temp.open().await;
    let path = temp.base.join("tree");
    repository
        .add_worktree(&path, "task")
        .await
        .expect("creates");
    fs::write(path.join("unsaved.txt"), "work").expect("write");

    let refused = repository.remove_worktree(&path, Removal::Safe).await;

    assert!(matches!(refused, Err(Error::UncommittedChanges)));
    assert!(path.join("unsaved.txt").exists());
    repository
        .remove_worktree(&path, Removal::DiscardChanges)
        .await
        .expect("removes");
    assert!(!path.exists());
}

#[tokio::test]
async fn keeps_a_worktree_with_commits_on_no_branch() {
    let temp = Temp::new();
    let repository = temp.open().await;
    let path = temp.base.join("tree");
    repository
        .add_worktree(&path, "task")
        .await
        .expect("creates");
    git_in(&path, &["switch", "--quiet", "--detach"]);
    git_in(
        &path,
        &["commit", "--quiet", "--allow-empty", "-m", "loose"],
    );

    let refused = repository.remove_worktree(&path, Removal::Safe).await;

    assert!(matches!(refused, Err(Error::UnreferencedCommits)));
    assert!(path.exists());
}

#[tokio::test]
async fn never_removes_the_main_folder_or_a_stranger() {
    let temp = Temp::new();
    let repository = temp.open().await;
    for path in [temp.root(), temp.base.clone()] {
        let result = repository
            .remove_worktree(&path, Removal::DiscardChanges)
            .await;
        assert!(matches!(result, Err(Error::UnknownWorktree(_))));
    }
    assert!(temp.root().join("a.txt").exists());
}

#[tokio::test]
async fn rejects_a_folder_without_git() {
    let temp = Temp::new();
    assert!(matches!(
        Repository::open(&temp.base).await,
        Err(Error::NotARepository(_))
    ));
}

mod issue_worktree {
    use super::*;
    use kira_git::IssueWork;

    fn work(branch: &str) -> IssueWork {
        IssueWork {
            number: 7,
            title: "t".into(),
            branch: branch.into(),
            base: "main".into(),
            first_message: String::new(),
        }
    }

    /// A clone of a repository whose `main` then gets a new commit.
    fn behind_origin() -> (Temp, PathBuf) {
        let temp = Temp::new();
        let origin = temp.base.join("origin.git");
        git_in(
            &temp.base,
            &["clone", "--quiet", "--bare", "repo", "origin.git"],
        );
        temp.git(&["remote", "add", "origin", origin.to_str().expect("utf-8")]);
        // Another clone pushes a commit this one has not seen.
        git_in(&temp.base, &["clone", "--quiet", "origin.git", "other"]);
        let other = temp.base.join("other");
        fs::write(other.join("new.txt"), "new\n").expect("write");
        git_in(&other, &["add", "--all"]);
        git_in(
            &other,
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.com",
                "commit",
                "--quiet",
                "--message=second",
            ],
        );
        git_in(&other, &["push", "--quiet", "origin", "main"]);
        (temp, other)
    }

    fn head(dir: &Path) -> String {
        let output = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(dir)
            .output()
            .expect("git runs");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    #[tokio::test]
    async fn starts_from_the_latest_default_branch() {
        let (temp, other) = behind_origin();
        let repository = temp.open().await;
        let path = temp.base.join("tree");

        let tree = repository
            .add_issue_worktree(&path, &work("feat/7-thing"))
            .await
            .expect("adds");

        assert_eq!(head(tree.root()), head(&other));
        assert!(path.join("new.txt").exists());
        let status = tree.status().await.expect("status");
        assert_eq!(status.branch.as_deref(), Some("feat/7-thing"));
        // Pushing must not go to `main`.
        let upstream = Command::new("git")
            .args(["rev-parse", "--abbrev-ref", "@{upstream}"])
            .current_dir(&path)
            .status()
            .expect("git runs");
        assert!(!upstream.success());
    }

    #[tokio::test]
    async fn never_overwrites_a_branch_of_the_issue() {
        let (temp, other) = behind_origin();
        let repository = temp.open().await;
        temp.git(&["branch", "fix/7-other-name"]);

        let local = repository
            .add_issue_worktree(&temp.base.join("a"), &work("feat/7-thing"))
            .await;
        assert!(matches!(local, Err(Error::BranchExists(name)) if name == "fix/7-other-name"));

        temp.git(&["branch", "--delete", "--quiet", "fix/7-other-name"]);
        git_in(&other, &["push", "--quiet", "origin", "main:feat/7-thing"]);
        let remote = repository
            .add_issue_worktree(&temp.base.join("b"), &work("feat/7-thing"))
            .await;
        assert!(matches!(remote, Err(Error::BranchExists(name)) if name == "feat/7-thing"));
        assert!(!temp.base.join("b").exists());

        // Other issues' branches do not count.
        temp.git(&["branch", "feat/70-thing"]);
        temp.git(&["branch", "feat/17-thing"]);
        git_in(
            &other,
            &["push", "--quiet", "origin", "--delete", "feat/7-thing"],
        );
        temp.git(&["fetch", "--quiet", "--prune", "origin"]);
        repository
            .add_issue_worktree(&temp.base.join("c"), &work("feat/7-thing"))
            .await
            .expect("adds");
    }
}

mod branch_worktree {
    use super::*;

    const BRANCH: &str = "feat/1-thing";

    fn commit(dir: &Path, file: &str) -> String {
        fs::write(dir.join(file), "new\n").expect("write");
        git_in(dir, &["add", "--all"]);
        let author = ["-c", "user.name=T", "-c", "user.email=t@example.com"];
        let message = format!("--message={file}");
        git_in(
            dir,
            &[&author[..], &["commit", "--quiet", &message]].concat(),
        );
        head(dir)
    }

    fn head(dir: &Path) -> String {
        let output = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(dir)
            .output()
            .expect("git runs");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// A clone, and another one that pushed a branch with one commit.
    fn pushed() -> (Temp, PathBuf, String) {
        let temp = Temp::new();
        let origin = temp.base.join("origin.git");
        git_in(
            &temp.base,
            &["clone", "--quiet", "--bare", "repo", "origin.git"],
        );
        temp.git(&["remote", "add", "origin", origin.to_str().expect("utf-8")]);
        git_in(&temp.base, &["clone", "--quiet", "origin.git", "other"]);
        let other = temp.base.join("other");
        git_in(&other, &["switch", "--quiet", "--create", BRANCH]);
        let pushed = commit(&other, "pushed.txt");
        git_in(&other, &["push", "--quiet", "origin", BRANCH]);
        (temp, other, pushed)
    }

    #[tokio::test]
    async fn starts_at_the_commit_and_tracks_the_branch() {
        let (temp, _, pushed) = pushed();
        let repository = temp.open().await;
        assert_eq!(repository.worktree_of(BRANCH).await.expect("reads"), None);

        let tree = repository
            .add_branch_worktree(&temp.base.join("tree"), BRANCH, &pushed)
            .await
            .expect("adds");

        assert_eq!(head(tree.root()), pushed);
        let status = tree.status().await.expect("status");
        assert_eq!(status.branch.as_deref(), Some(BRANCH));
        assert_eq!(
            status.upstream.as_deref(),
            Some(format!("origin/{BRANCH}").as_str())
        );
        let found = repository.worktree_of(BRANCH).await.expect("reads");
        assert!(found.is_some_and(|tree| !tree.main && tree.path.ends_with("tree")));
    }

    #[tokio::test]
    async fn brings_a_local_branch_up_to_date_and_keeps_its_commits() {
        let (temp, other, first) = pushed();
        let repository = temp.open().await;
        temp.git(&["fetch", "--quiet", "origin"]);
        temp.git(&["branch", "--quiet", BRANCH, &first]);
        let second = commit(&other, "second.txt");
        git_in(&other, &["push", "--quiet", "origin", BRANCH]);
        let path = temp.base.join("tree");

        let tree = repository
            .add_branch_worktree(&path, BRANCH, &second)
            .await
            .expect("adds");
        assert_eq!(head(tree.root()), second);

        // Ahead: what was not pushed stays.
        let local = commit(&path, "local.txt");
        repository
            .remove_worktree(&path, Removal::Safe)
            .await
            .expect("removes");
        let tree = repository
            .add_branch_worktree(&path, BRANCH, &second)
            .await
            .expect("adds");
        assert_eq!(head(tree.root()), local);
    }

    #[tokio::test]
    async fn refuses_other_commits_without_touching_anything() {
        let (temp, _, pushed) = pushed();
        let repository = temp.open().await;
        let path = temp.base.join("tree");
        let add = async |branch: &str, commit: &str| {
            repository.add_branch_worktree(&path, branch, commit).await
        };

        // A fork can have a branch named like one of `origin`.
        let other_commit = "0".repeat(40);
        for (branch, commit) in [(BRANCH, &other_commit), ("feat/2-missing", &pushed)] {
            let refused = add(branch, commit).await;
            assert!(matches!(refused, Err(Error::NotInOrigin(name)) if name == branch));
        }

        temp.git(&["switch", "--quiet", "--create", BRANCH]);
        let local = commit(&temp.root(), "local.txt");
        temp.git(&["switch", "--quiet", "main"]);
        let diverged = add(BRANCH, &pushed).await;
        assert!(matches!(diverged, Err(Error::Diverged(name)) if name == BRANCH));

        assert!(!path.exists());
        temp.git(&["switch", "--quiet", BRANCH]);
        assert_eq!(head(&temp.root()), local);
    }
}

mod overlap {
    use super::*;

    /// The project folder and a worktree of it, both at the same commit.
    async fn two() -> (Temp, Repository, Repository) {
        let temp = Temp::new();
        temp.write("b.txt", "b\n");
        temp.write("c.txt", "c\n");
        temp.git(&["add", "--all"]);
        temp.git(&["commit", "--quiet", "--message=more"]);
        let here = temp.open().await;
        let there = here
            .add_worktree(&temp.base.join("tree"), "other")
            .await
            .expect("adds");
        (temp, here, there)
    }

    #[tokio::test]
    async fn finds_what_both_changed_committed_or_not() {
        let (temp, here, there) = two().await;
        let tree = there.root().to_path_buf();
        let write = |path: &str, text: &str| fs::write(tree.join(path), text).expect("write");

        // Committed here, uncommitted there.
        temp.write("a.txt", "mine\n");
        temp.git(&["commit", "--quiet", "--all", "--message=mine"]);
        write("a.txt", "theirs\n");
        // New on both sides.
        temp.write("new.txt", "mine\n");
        write("new.txt", "other\n");
        // Deleted here, changed there.
        fs::remove_file(temp.root().join("c.txt")).expect("removes");
        write("c.txt", "changed\n");
        // Only on one side.
        temp.write("b.txt", "mine\n");
        write("only.txt", "theirs\n");
        // The same on both.
        temp.write("same.txt", "same\n");
        write("same.txt", "same\n");

        let expected = ["a.txt", "c.txt", "new.txt"];
        assert_eq!(here.overlap(&there).await.expect("compares"), expected);
        assert_eq!(there.overlap(&here).await.expect("compares"), expected);
    }

    #[tokio::test]
    async fn merged_work_no_longer_overlaps() {
        let (temp, here, there) = two().await;
        fs::write(there.root().join("a.txt"), "theirs\n").expect("write");
        git_in(there.root(), &["commit", "--quiet", "--all", "--message=t"]);
        temp.git(&["merge", "--quiet", "other"]);
        temp.write("a.txt", "after the merge\n");

        assert!(here.overlap(&there).await.expect("compares").is_empty());
    }
}
