//! The `PATH` agents get.
//!
//! An app opened from the desktop has a minimal one, so agents would not find the tools the user
//! has in a terminal. It is completed with the one of the login shell, read once. Windows gives
//! apps the user's `PATH`, so nothing is run or changed there.

#[cfg(unix)]
pub(crate) use unix::agent_path;

/// Reads the `PATH` agents will get, so the first one does not wait for it. Dropping the future
/// ends the shell.
pub async fn load_agent_path() {
    #[cfg(unix)]
    agent_path().await;
}

#[cfg(unix)]
mod unix {
    use std::{
        env,
        ffi::{OsStr, OsString},
        os::unix::ffi::OsStringExt,
        path::PathBuf,
        process::Stdio,
        time::Duration,
    };

    use tokio::{io::AsyncReadExt, process::Command, sync::OnceCell, time::timeout};

    use crate::{ProcessTree, locate::usual_folders};

    /// How long the shell gets to run the user's startup files.
    const TIME_LIMIT: Duration = Duration::from_secs(5);
    /// What the startup files may print before the shell is given up on.
    const MAX_OUTPUT_BYTES: usize = 256 * 1024;
    /// Around the value, because startup files print too.
    const MARK: &[u8] = b"__KIRA_PATH__";
    const PRINT_PATH: &str = r#"printf '__KIRA_PATH__%s__KIRA_PATH__' "$PATH""#;

    /// The `PATH` for agents, or none to let them inherit Kira's. The first call waits for the
    /// shell, up to a limit.
    pub(crate) async fn agent_path() -> Option<&'static OsStr> {
        static AGENT_PATH: OnceCell<Option<OsString>> = OnceCell::const_new();
        AGENT_PATH
            .get_or_init(|| async {
                let shell = match login_shell() {
                    Some(command) => read(command, TIME_LIMIT).await,
                    None => None,
                };
                combine(shell, env::var_os("PATH"), usual_folders())
            })
            .await
            .as_deref()
    }

    /// The command that prints the `PATH` of the user's shell. None if Kira was started from a
    /// terminal: it already has that `PATH`, maybe with changes made there on purpose.
    fn login_shell() -> Option<Command> {
        if env::var_os("TERM").is_some() {
            return None;
        }
        let mut command = Command::new(env::var_os("SHELL")?);
        // Interactive too: many installers write to the files only those shells read.
        command
            .args(["-i", "-l", "-c", PRINT_PATH])
            // Oh My Zsh would ask to update itself, or open tmux.
            .env("DISABLE_AUTO_UPDATE", "true")
            .env("ZSH_TMUX_AUTOSTART", "false");
        Some(command)
    }

    /// Runs `command` until it prints the marked `PATH`, then ends everything it started.
    async fn read(mut command: Command, limit: Duration) -> Option<OsString> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // SAFETY: `setsid` is async-signal-safe and touches no memory. In a session of its own,
        // an interactive shell cannot take over the terminal Kira may have been started from.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut tree = ProcessTree::new(command.spawn().ok()?);
        let mut stdout = tree.child.stdout.take()?;
        timeout(limit, async {
            let mut output = Vec::new();
            // Not until the end: something left in the background may keep the output open.
            while output.len() < MAX_OUTPUT_BYTES
                && matches!(stdout.read_buf(&mut output).await, Ok(1..))
            {
                if let Some(path) = marked(&output) {
                    return Some(path);
                }
            }
            None
        })
        .await
        .ok()
        .flatten()
    }

    /// What is between the first two marks.
    fn marked(output: &[u8]) -> Option<OsString> {
        let find = |text: &[u8]| text.windows(MARK.len()).position(|part| part == MARK);
        let value = output.get(find(output)? + MARK.len()..)?;
        let value = value.get(..find(value)?)?;
        (!value.is_empty()).then(|| OsString::from_vec(value.to_vec()))
    }

    /// Joins the folders in order, each once. Relative ones are left out: in the folder of a
    /// project they would run whatever it contains.
    fn combine(
        shell: Option<OsString>,
        inherited: Option<OsString>,
        usual: impl Iterator<Item = PathBuf>,
    ) -> Option<OsString> {
        let mut folders: Vec<PathBuf> = Vec::new();
        let known = [shell, inherited].into_iter().flatten();
        for folder in known
            .flat_map(|path| env::split_paths(&path).collect::<Vec<_>>())
            .chain(usual)
        {
            if folder.is_absolute() && !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        env::join_paths(folders).ok()
    }

    #[cfg(test)]
    mod tests {
        use std::time::Instant;

        use super::*;

        fn sh(script: &str) -> Command {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", script]);
            command
        }

        #[tokio::test]
        async fn reads_the_path_among_other_output() {
            let script = format!("echo welcome; PATH=/a:/b; {PRINT_PATH}; echo bye");
            let path = read(sh(&script), TIME_LIMIT).await;
            assert_eq!(path, Some("/a:/b".into()));
        }

        #[tokio::test]
        async fn does_not_wait_for_what_the_shell_leaves_running() {
            let started = Instant::now();
            let script = format!("sleep 30 & {PRINT_PATH}; wait");
            assert!(read(sh(&script), TIME_LIMIT).await.is_some());
            assert!(started.elapsed() < TIME_LIMIT);
        }

        #[tokio::test]
        async fn gives_up_on_a_shell_that_hangs_or_fails() {
            let started = Instant::now();
            let limit = Duration::from_millis(200);
            assert_eq!(read(sh("sleep 30"), limit).await, None);
            assert!(started.elapsed() < Duration::from_secs(10));
            assert_eq!(read(sh("exit 1"), TIME_LIMIT).await, None);
            assert_eq!(read(Command::new("/no/such/shell"), limit).await, None);
        }

        #[test]
        fn puts_the_shell_first_and_drops_repeated_and_relative_folders() {
            let path = combine(
                Some("/brew:/usr/bin:.:".into()),
                Some("/usr/bin:/bin".into()),
                ["/brew", "/usual"].map(PathBuf::from).into_iter(),
            );
            assert_eq!(path, Some("/brew:/usr/bin:/bin:/usual".into()));
        }

        #[test]
        fn without_a_shell_adds_the_usual_folders() {
            let usual = ["/usual"].map(PathBuf::from).into_iter();
            let path = combine(None, Some("/usr/bin".into()), usual);
            assert_eq!(path, Some("/usr/bin:/usual".into()));
        }
    }
}
