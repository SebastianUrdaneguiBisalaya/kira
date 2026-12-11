//! Creating projects in temporary folders, with a local remote and a fake `gh`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use kira_git::{Error, Repository, Selection, create_project_folder};

/// A throwaway folder, deleted on drop.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kira-new-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("folder");
        Self(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn set_identity(dir: &Path) {
    git(dir, &["config", "user.name", "Test"]);
    git(dir, &["config", "user.email", "test@example.com"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["config", "core.hooksPath", "hooks-disabled"]);
}

#[tokio::test]
async fn starts_a_project_and_publishes_it() {
    let temp = Temp::new("publish");
    let remote = temp.0.join("remote.git");
    git(&temp.0, &["init", "--quiet", "--bare", "remote.git"]);

    let folder = create_project_folder(&temp.0, "app").expect("creates");
    let repository = Repository::init(&folder).await.expect("initializes");
    set_identity(&folder);
    fs::write(folder.join(".gitignore"), ".env\n").expect("write");
    fs::write(folder.join(".env"), "SECRET=1").expect("write");
    fs::write(folder.join("main.rs"), "fn main() {}").expect("write");

    let preview = repository.upload_preview().await.expect("previews");
    assert_eq!(preview.files, [".gitignore", "main.rs"]);

    repository
        .commit("first", &Selection::All)
        .await
        .expect("commits");
    git(
        &folder,
        &["remote", "add", "origin", remote.to_str().expect("utf-8")],
    );
    repository.publish().await.expect("pushes");

    assert_eq!(
        git(&remote, &["rev-parse", "main"]),
        git(&folder, &["rev-parse", "HEAD"])
    );
}

#[tokio::test]
async fn leaves_an_existing_repository_alone() {
    let temp = Temp::new("existing");
    git(&temp.0, &["init", "--quiet", "--initial-branch=trunk"]);
    set_identity(&temp.0);
    git(
        &temp.0,
        &["commit", "--quiet", "--allow-empty", "-m", "kept"],
    );

    Repository::init(&temp.0).await.expect("opens");

    assert_eq!(git(&temp.0, &["branch", "--show-current"]), "trunk");
    assert_eq!(git(&temp.0, &["log", "--format=%s"]), "kept");
}

#[test]
fn creates_only_new_folders_directly_inside() {
    let temp = Temp::new("folders");
    fs::create_dir(temp.0.join("taken")).expect("folder");

    for name in ["", "..", "a/b", "/tmp/x"] {
        assert!(matches!(
            create_project_folder(&temp.0, name),
            Err(Error::InvalidName(_))
        ));
    }
    assert!(create_project_folder(&temp.0, "taken").is_err());
}
