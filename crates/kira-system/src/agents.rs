//! Agent CLIs installed on this computer, for onboarding.
//!
//! The providers Kira has a driver for are found by their driver. The others
//! are only looked for by executable name: they are never run, and no account
//! or credential of theirs is read.

use std::{env, path::PathBuf};

use serde::Serialize;
use ts_rs::TS;

/// An agent CLI and whether it can be used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct AgentCli {
    /// Provider id, as stored with sessions for the supported ones.
    pub id: String,
    /// Name to show.
    pub name: String,
    /// Its executable is on this computer.
    pub installed: bool,
    /// Kira has a driver for it.
    pub supported: bool,
}

/// CLIs Kira has no driver for yet: id, name and executable.
const UNSUPPORTED: [(&str, &str, &str); 3] = [
    ("codex", "Codex", "codex"),
    ("opencode", "OpenCode", "opencode"),
    ("gemini", "Gemini CLI", "gemini"),
];

/// Every known agent CLI: the `supported` ones, as their drivers report
/// them, then the others, with whether each is installed.
pub fn agent_clis(supported: Vec<AgentCli>) -> Vec<AgentCli> {
    with_others(supported, &search_folders())
}

fn with_others(mut clis: Vec<AgentCli>, folders: &[PathBuf]) -> Vec<AgentCli> {
    for (id, name, program) in UNSUPPORTED {
        // A driver, once written, takes over its CLI.
        if clis.iter().any(|cli| cli.id == id) {
            continue;
        }
        clis.push(AgentCli {
            id: id.to_owned(),
            name: name.to_owned(),
            installed: is_in(folders, program),
            supported: false,
        });
    }
    clis
}

/// `PATH`, and where these CLIs usually install themselves: apps opened from
/// the desktop do not get the shell's `PATH`.
fn search_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = env::home_dir() {
        let usual = [".local/bin", ".bun/bin", ".npm-global/bin", ".volta/bin"];
        folders.extend(usual.map(|dir| home.join(dir)));
    }
    folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    folders
}

fn is_in(folders: &[PathBuf], program: &str) -> bool {
    let names: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    folders.iter().any(|dir| {
        names
            .iter()
            .any(|extension| dir.join(format!("{program}{extension}")).is_file())
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn cli(id: &str, installed: bool, supported: bool) -> (String, bool, bool) {
        (id.to_owned(), installed, supported)
    }

    #[test]
    fn finds_installed_clis_and_keeps_the_supported_ones() {
        let root = env::temp_dir().join(format!("kira-agents-{}", std::process::id()));
        let bin = root.join("bin");
        fs::create_dir_all(&bin).expect("folder");
        let program = if cfg!(windows) { "codex.cmd" } else { "codex" };
        fs::write(bin.join(program), "").expect("file");
        // A folder with the name is not a program.
        fs::create_dir_all(bin.join("gemini")).expect("folder");
        let claude = AgentCli {
            id: "claude".into(),
            name: "Claude Code".into(),
            installed: false,
            supported: true,
        };

        let found = with_others(vec![claude], &[bin]);
        let _ = fs::remove_dir_all(&root);

        let found: Vec<_> = found
            .into_iter()
            .map(|cli| (cli.id, cli.installed, cli.supported))
            .collect();
        assert_eq!(
            found,
            [
                cli("claude", false, true),
                cli("codex", true, false),
                cli("opencode", false, false),
                cli("gemini", false, false),
            ]
        );
    }

    #[test]
    fn a_driver_replaces_its_entry() {
        let codex = AgentCli {
            id: "codex".into(),
            name: "Codex".into(),
            installed: true,
            supported: true,
        };

        let found = with_others(vec![codex.clone()], &[]);

        assert_eq!(found.iter().filter(|cli| cli.id == "codex").count(), 1);
        assert_eq!(found[0], codex);
        assert!(
            found[1..]
                .iter()
                .all(|cli| !cli.installed && !cli.supported)
        );
    }
}
