//! File search in temporary folders, with and without git.

use std::{fs, path::PathBuf, process::Command};

use kira_git::search_files;

/// A folder with some files, deleted on drop.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kira-search-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for file in [
            "src/main.rs",
            "src/domain.rs",
            "docs/main-idea/notes.md",
            "node_modules/pkg/main.js",
        ] {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            fs::write(path, "").expect("file");
        }
        Self(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn ranks_names_first_and_respects_gitignore() {
    let temp = Temp::new("git");
    let status = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&temp.0)
        .status()
        .expect("git runs");
    assert!(status.success());
    fs::write(temp.0.join(".gitignore"), "node_modules/\n").expect("write");

    let found = search_files(&temp.0, "MAIN", 0).await.expect("searches");

    assert_eq!(
        found,
        ["src/main.rs", "src/domain.rs", "docs/main-idea/notes.md"]
    );
    let letters = search_files(&temp.0, "smr", 0).await.expect("searches");
    assert!(letters.contains(&"src/main.rs".to_owned()), "{letters:?}");
}

#[tokio::test]
async fn works_without_git_and_limits_results() {
    let temp = Temp::new("plain");

    let all = search_files(&temp.0, "", 0).await.expect("searches");
    let one = search_files(&temp.0, "main", 1).await.expect("searches");

    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(one, ["src/main.rs"]);
}
