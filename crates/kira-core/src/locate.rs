//! Finds an installed CLI.
//!
//! Apps launched from the desktop (macOS Finder in particular) get a minimal
//! `PATH`, so the usual install locations are searched as well.

use std::{env, path::PathBuf};

/// Where CLIs usually are, in the user's home.
const HOME_FOLDERS: [&str; 4] = [".local/bin", ".bun/bin", ".npm-global/bin", ".volta/bin"];
/// Where CLIs usually are, outside it.
const SYSTEM_FOLDERS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// The folders where CLIs usually are.
#[cfg(unix)]
pub(crate) fn usual_folders() -> impl Iterator<Item = PathBuf> {
    let home = env::home_dir();
    HOME_FOLDERS
        .iter()
        .filter_map(move |dir| home.as_ref().map(|home| home.join(dir)))
        .chain(SYSTEM_FOLDERS.map(PathBuf::from))
}

/// Returns the first executable called `name`: in `PATH`, in `extra` folders of the user's home,
/// where a provider has its own installer, or where CLIs usually are.
pub fn find_program(name: &str, extra: &[&str]) -> Option<PathBuf> {
    let from_path = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    let home = env::home_dir();
    let in_home = HOME_FOLDERS
        .iter()
        .chain(extra)
        .filter_map(|dir| home.as_ref().map(|home| home.join(dir)));
    let system = SYSTEM_FOLDERS.map(PathBuf::from);
    let file_names = if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd")]
    } else {
        vec![name.to_owned()]
    };

    from_path
        .into_iter()
        .chain(in_home)
        .chain(system)
        .flat_map(|dir| {
            file_names
                .iter()
                .map(move |file| dir.join(file))
                .collect::<Vec<_>>()
        })
        .find(|candidate| candidate.is_file())
}
