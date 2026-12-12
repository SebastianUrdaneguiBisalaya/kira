//! Restore points against temporary repositories.

use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

use kira_git::Repository;

/// A repository with `a.txt` committed and `ignored/` ignored, deleted on
/// drop.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("kira-restore-{}-{number}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        let temp = Self(dir);
        temp.git(&["init", "--quiet", "--initial-branch=main"]);
        temp.git(&["config", "user.name", "Test"]);
        temp.git(&["config", "user.email", "test@example.com"]);
        temp.git(&["config", "commit.gpgsign", "false"]);
        temp.git(&["config", "core.hooksPath", "hooks-disabled"]);
        temp.write(".gitignore", "ignored\n");
        temp.write("a.txt", "one\n");
        temp.git(&["add", "--all"]);
        temp.git(&["commit", "--quiet", "--message=first"]);
        temp
    }

    fn write(&self, path: &str, contents: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(path, contents).expect("write");
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.0.join(path)).ok()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    async fn open(&self) -> Repository {
        Repository::open(&self.0).await.expect("opens")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Restores `target` and returns the snapshot that undoes it.
async fn restore(repository: &Repository, target: &str) -> String {
    let pending = repository
        .prepare_restore("s1", target)
        .await
        .expect("prepares");
    let saved = pending.saved().to_owned();
    pending.apply().await.expect("restores");
    saved
}

#[tokio::test]
async fn brings_files_back_and_can_be_undone() {
    let temp = Temp::new();
    temp.write("a.txt", "uncommitted\n");
    temp.write("new/untracked.txt", "mine\n");
    let repository = temp.open().await;
    let point = repository.save_restore_point("s1").await.expect("saves");

    temp.write("a.txt", "broken by the agent\n");
    fs::remove_file(temp.0.join("new/untracked.txt")).expect("removes");
    temp.write("junk.txt", "junk\n");
    temp.write("ignored/build", "output\n");
    let undo = restore(&repository, &point).await;

    assert_eq!(temp.read("a.txt").as_deref(), Some("uncommitted\n"));
    assert_eq!(temp.read("new/untracked.txt").as_deref(), Some("mine\n"));
    assert_eq!(temp.read("junk.txt"), None);
    assert_eq!(temp.read("ignored/build").as_deref(), Some("output\n"));

    restore(&repository, &undo).await;

    assert_eq!(temp.read("a.txt").as_deref(), Some("broken by the agent\n"));
    assert_eq!(temp.read("junk.txt").as_deref(), Some("junk\n"));
    assert_eq!(temp.read("new/untracked.txt"), None);
}

#[tokio::test]
async fn leaves_branches_commits_and_staged_changes_alone() {
    let temp = Temp::new();
    temp.write("a.txt", "staged\n");
    temp.git(&["add", "a.txt"]);
    temp.write("a.txt", "not staged\n");
    temp.write("untracked.txt", "new\n");
    let state = |temp: &Temp| {
        (
            temp.git(&["rev-parse", "HEAD"]),
            temp.git(&["branch", "--all"]),
            temp.git(&["diff", "--cached"]),
            temp.git(&["status", "--porcelain"]),
        )
    };
    let before = state(&temp);
    let repository = temp.open().await;

    let point = repository.save_restore_point("s1").await.expect("saves");
    assert_eq!(state(&temp), before);

    restore(&repository, &point).await;
    assert_eq!(state(&temp), before);
}

#[tokio::test]
async fn saves_ignored_files_before_overwriting_them() {
    let temp = Temp::new();
    temp.write("secret", "old\n");
    temp.write("folder", "a file\n");
    let repository = temp.open().await;
    let point = repository.save_restore_point("s1").await.expect("saves");

    // Both become ignored, so a plain snapshot would no longer hold them.
    temp.write(".gitignore", "ignored\nsecret\nfolder\n");
    temp.write("secret", "precious\n");
    fs::remove_file(temp.0.join("folder")).expect("removes");
    temp.write("folder/inside", "also precious\n");
    let undo = restore(&repository, &point).await;
    assert_eq!(temp.read("secret").as_deref(), Some("old\n"));
    assert_eq!(temp.read("folder").as_deref(), Some("a file\n"));

    restore(&repository, &undo).await;
    assert_eq!(temp.read("secret").as_deref(), Some("precious\n"));
    assert_eq!(
        temp.read("folder/inside").as_deref(),
        Some("also precious\n")
    );
}

#[tokio::test]
async fn deleted_points_lose_their_ref() {
    let temp = Temp::new();
    let repository = temp.open().await;
    let point = repository.save_restore_point("s1").await.expect("saves");
    assert!(temp.git(&["for-each-ref", "refs/kira"]).contains(&point));

    repository
        .delete_restore_point("s1", &point)
        .await
        .expect("deletes");

    assert_eq!(temp.git(&["for-each-ref", "refs/kira"]), "");
}

#[tokio::test]
async fn tells_whether_the_files_differ_from_a_snapshot() {
    let temp = Temp::new();
    let repository = temp.open().await;
    let point = repository.save_restore_point("s1").await.expect("saves");
    let snapshot = repository.snapshot_tree(&point).await.expect("tree");

    // Nothing changed, so restoring would do nothing.
    assert_eq!(repository.files_tree().await.expect("tree"), snapshot);

    temp.write("a.txt", "changed\n");
    assert_ne!(repository.files_tree().await.expect("tree"), snapshot);

    temp.write("a.txt", "one\n");
    assert_eq!(repository.files_tree().await.expect("tree"), snapshot);
}
