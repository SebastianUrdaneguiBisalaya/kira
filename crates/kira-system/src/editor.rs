//! Code editors installed on this computer.

use std::{
    env,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Serialize;
use ts_rs::TS;

use crate::{Error, Result, launch};

/// An editor Kira can open folders in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Editor {
    /// Identifier to open it with.
    pub id: String,
    /// Display name.
    pub name: String,
}

struct Known {
    id: &'static str,
    name: &'static str,
    /// Its command line launcher.
    command: &'static str,
    /// Its application on macOS, where launchers are often not in `PATH`.
    app: &'static str,
}

const fn known(
    id: &'static str,
    name: &'static str,
    command: &'static str,
    app: &'static str,
) -> Known {
    Known {
        id,
        name,
        command,
        app,
    }
}

const KNOWN: [Known; 6] = [
    known("vscode", "VS Code", "code", "Visual Studio Code.app"),
    known("cursor", "Cursor", "cursor", "Cursor.app"),
    known("zed", "Zed", "zed", "Zed.app"),
    known("windsurf", "Windsurf", "windsurf", "Windsurf.app"),
    known("sublime", "Sublime Text", "subl", "Sublime Text.app"),
    known("idea", "IntelliJ IDEA", "idea", "IntelliJ IDEA.app"),
];

#[derive(Debug, PartialEq, Eq)]
enum Install {
    Program(PathBuf),
    App(PathBuf),
}

/// Where to look.
struct Places {
    path: Vec<PathBuf>,
    apps: Vec<PathBuf>,
}

impl Places {
    fn of_this_computer() -> Self {
        let path = env::var_os("PATH")
            .map(|path| env::split_paths(&path).collect())
            .unwrap_or_default();
        let mut apps = Vec::new();
        if cfg!(target_os = "macos") {
            apps.push(PathBuf::from("/Applications"));
            apps.extend(env::var_os("HOME").map(|home| Path::new(&home).join("Applications")));
        }
        Self { path, apps }
    }

    fn find(&self, editor: &Known) -> Option<Install> {
        let app = self
            .apps
            .iter()
            .map(|dir| dir.join(editor.app))
            .find(|app| app.is_dir());
        if let Some(app) = app {
            return Some(Install::App(app));
        }
        let names: &[&str] = if cfg!(windows) {
            &[".cmd", ".exe"]
        } else {
            &[""]
        };
        self.path
            .iter()
            .flat_map(|dir| {
                names
                    .iter()
                    .map(move |extension| dir.join(format!("{}{extension}", editor.command)))
            })
            .find(|program| program.is_file())
            .map(Install::Program)
    }

    fn installed(&self) -> Vec<Editor> {
        KNOWN
            .iter()
            .filter(|editor| self.find(editor).is_some())
            .map(|editor| Editor {
                id: editor.id.to_owned(),
                name: editor.name.to_owned(),
            })
            .collect()
    }
}

/// The editors found on this computer.
pub fn editors() -> Vec<Editor> {
    Places::of_this_computer().installed()
}

/// Opens a folder in the editor with this id.
///
/// # Errors
///
/// Fails if `dir` is not an existing absolute folder, the editor is not
/// installed or it cannot be started.
pub fn open_in_editor(id: &str, dir: &Path) -> Result<()> {
    // A relative path could be read as an option.
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(Error::NotADirectory(dir.to_path_buf()));
    }
    let places = Places::of_this_computer();
    let install = KNOWN
        .iter()
        .find(|editor| editor.id == id)
        .and_then(|editor| places.find(editor))
        .ok_or_else(|| Error::UnknownEditor(id.to_owned()))?;
    let command = match install {
        Install::Program(program) => {
            let mut command = Command::new(program);
            command.arg(dir);
            command
        }
        Install::App(app) => {
            let mut command = Command::new("open");
            command.args([OsStr::new("-a"), app.as_os_str(), dir.as_os_str()]);
            command
        }
    };
    launch(command)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn finds_editors_by_command_or_application() {
        let root = env::temp_dir().join(format!("kira-editors-{}", std::process::id()));
        let bin = root.join("bin");
        let apps = root.join("apps");
        fs::create_dir_all(&bin).expect("folder");
        fs::create_dir_all(apps.join("Cursor.app")).expect("folder");
        let launcher = if cfg!(windows) { "code.cmd" } else { "code" };
        fs::write(bin.join(launcher), "").expect("file");

        let found = Places {
            path: vec![bin],
            apps: vec![apps],
        }
        .installed();
        fs::remove_dir_all(&root).expect("cleans up");

        let ids: Vec<_> = found.iter().map(|editor| editor.id.as_str()).collect();
        assert_eq!(ids, ["vscode", "cursor"]);
    }

    #[test]
    fn only_opens_existing_folders_in_known_editors() {
        assert!(matches!(
            open_in_editor("vscode", Path::new("--help")),
            Err(Error::NotADirectory(_))
        ));
        assert!(matches!(
            open_in_editor("notepad", &env::temp_dir()),
            Err(Error::UnknownEditor(_))
        ));
    }
}
