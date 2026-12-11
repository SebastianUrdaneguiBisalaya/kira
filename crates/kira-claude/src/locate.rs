//! Finds the installed CLI.
//!
//! Apps launched from the desktop (macOS Finder in particular) get a minimal
//! `PATH`, so the usual install locations are searched as well.

use std::{env, path::PathBuf};

/// Returns the first executable called `name`.
pub(crate) fn find(name: &str) -> Option<PathBuf> {
    let from_path = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    let home = env::home_dir();
    let in_home = [".local/bin", ".claude/local", ".bun/bin"]
        .into_iter()
        .filter_map(|dir| home.as_ref().map(|home| home.join(dir)));
    let system = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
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
