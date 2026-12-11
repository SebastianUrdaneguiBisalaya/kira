//! Finding files to mention with `@`.

use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
};

use crate::{Result, run::Run};

/// Most results returned.
const MAX_RESULTS: usize = 100;
/// Most files examined in a folder without git.
const MAX_WALKED: usize = 20_000;
/// Folders without git that hold generated files.
const SKIPPED: [&str; 6] = [".git", "node_modules", "target", "dist", "build", ".venv"];

/// Files under `dir` whose path matches `query`, best matches first, relative
/// to `dir`. Letters of the query must appear in order, ignoring case. In a
/// repository, what `.gitignore` excludes is left out. `limit` of zero means
/// the maximum of 100.
///
/// # Errors
///
/// Fails if git is not installed or the folder cannot be read.
pub async fn search_files(dir: &Path, query: &str, limit: usize) -> Result<Vec<String>> {
    let args = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ];
    let output = Run::git(dir, args).output().await?;
    let query = query.to_lowercase();
    let limit = match limit {
        0 => MAX_RESULTS,
        limit => limit.min(MAX_RESULTS),
    };
    let dir = dir.to_path_buf();
    let found = tokio::task::spawn_blocking(move || {
        if output.success {
            let paths = output
                .stdout
                .split(|&byte| byte == 0)
                .filter(|path| !path.is_empty())
                .map(String::from_utf8_lossy);
            Ok(best(paths, &query, limit))
        } else {
            // Not a repository.
            walk(&dir).map(|paths| best(paths.into_iter(), &query, limit))
        }
    })
    .await
    .map_err(std::io::Error::other)?;
    Ok(found?)
}

fn best(paths: impl Iterator<Item = impl AsRef<str>>, query: &str, limit: usize) -> Vec<String> {
    let mut matches: Vec<(u8, usize, String)> = paths
        .filter_map(|path| {
            let path = path.as_ref();
            let rank = rank(&path.to_lowercase(), query)?;
            Some((rank, path.len(), path.to_owned()))
        })
        .collect();
    matches.sort_unstable();
    matches.truncate(limit);
    matches.into_iter().map(|(_, _, path)| path).collect()
}

/// Lower is better; `None` does not match.
fn rank(path: &str, query: &str) -> Option<u8> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if name.starts_with(query) {
        Some(0)
    } else if name.contains(query) {
        Some(1)
    } else if path.contains(query) {
        Some(2)
    } else {
        let mut letters = path.chars();
        query
            .chars()
            .all(|wanted| letters.any(|letter| letter == wanted))
            .then_some(3)
    }
}

/// Files of a folder that is not a repository, nearest first. Links are not
/// followed.
fn walk(root: &Path) -> std::io::Result<Vec<String>> {
    let mut files = Vec::new();
    let mut pending = VecDeque::from([PathBuf::new()]);
    while let Some(relative) = pending.pop_front() {
        let entries = match fs::read_dir(root.join(&relative)) {
            Ok(entries) => entries,
            // Only the folder asked for must be readable.
            Err(error) if relative.as_os_str().is_empty() => return Err(error),
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            let path = relative.join(&name);
            if kind.is_dir() {
                if !SKIPPED.iter().any(|skipped| name == *skipped) {
                    pending.push_back(path);
                }
            } else if kind.is_file() {
                // Forward slashes everywhere, as git prints them.
                files.push(path.to_string_lossy().replace('\\', "/"));
                if files.len() == MAX_WALKED {
                    return Ok(files);
                }
            }
        }
    }
    Ok(files)
}
