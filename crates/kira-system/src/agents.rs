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
const UNSUPPORTED: [(&str, &str, &str); 2] = [
    ("opencode", "OpenCode", "opencode"),
    ("antigravity", "Antigravity CLI", "agy"),
];

/// Every known agent CLI: the `supported` ones, as their drivers report
/// them, then the others, with whether each is installed.
pub fn agent_clis(supported: Vec<AgentCli>) -> Vec<AgentCli> {
    with_others(supported, &search_folders())
}

fn with_others(mut clis: Vec<AgentCli>, folders: &[PathBuf]) -> Vec<AgentCli> {
    for (id, name, program) in UNSUPPORTED {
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
        let usual = [
            ".local/bin",
            ".bun/bin",
            ".npm-global/bin",
            ".volta/bin",
            // Where the install script of OpenCode puts it.
            ".opencode/bin",
        ];
        folders.extend(usual.map(|dir| home.join(dir)));
    }
    // Where Antigravity CLI installs itself on Windows; the variable exists only there.
    if let Some(data) = env::var_os("LOCALAPPDATA") {
        folders.push(PathBuf::from(data).join("agy/bin"));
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
        let program = if cfg!(windows) {
            "opencode.cmd"
        } else {
            "opencode"
        };
        fs::write(bin.join(program), "").expect("file");
        // A folder with the name is not a program.
        fs::create_dir_all(bin.join("agy")).expect("folder");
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
                cli("opencode", true, false),
                cli("antigravity", false, false),
            ]
        );
    }
}
