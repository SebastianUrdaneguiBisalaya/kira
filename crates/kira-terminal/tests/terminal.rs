//! Real pseudo-terminals running `/bin/sh`.

#![cfg(unix)]

use std::{path::PathBuf, process::Command, time::Duration};

use kira_terminal::{Error, Program, Size, Terminal, TerminalConfig, TerminalEvent};
use tokio::{sync::mpsc::Receiver, time::timeout};

const SIZE: Size = Size { rows: 24, cols: 80 };

fn script(text: &str) -> TerminalConfig {
    TerminalConfig {
        dir: std::env::temp_dir(),
        size: SIZE,
        program: Some(Program {
            path: "/bin/sh".into(),
            args: vec!["-c".into(), text.into()],
        }),
    }
}

/// Reads output until it contains `wanted`.
async fn read_until(events: &mut Receiver<TerminalEvent>, wanted: &str) -> String {
    let mut seen = String::new();
    timeout(Duration::from_secs(10), async {
        while !seen.contains(wanted) {
            match events.recv().await {
                Some(TerminalEvent::Output(bytes)) => {
                    seen.push_str(&String::from_utf8_lossy(&bytes));
                }
                other => panic!("waiting for {wanted:?}, got {other:?} after {seen:?}"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {wanted:?} in {seen:?}"));
    seen
}

async fn exit_code(events: &mut Receiver<TerminalEvent>) -> u32 {
    timeout(Duration::from_secs(10), async {
        while let Some(event) = events.recv().await {
            if let TerminalEvent::Exited { code } = event {
                return code;
            }
        }
        panic!("ended without an exit code");
    })
    .await
    .expect("exits")
}

/// Waits for a process to disappear.
async fn is_gone(id: &str) -> bool {
    for _ in 0..100 {
        let alive = Command::new("kill")
            .args(["-0", id])
            .stderr(std::process::Stdio::null())
            .status()
            .expect("kill runs")
            .success();
        if !alive {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

/// Starts a program that ignores hang-ups and has a child doing the same.
async fn stubborn() -> (Terminal, Receiver<TerminalEvent>, String) {
    let text = r#"trap '' HUP; sleep 60 & echo "child=$!."; wait"#;
    let (terminal, mut events) = Terminal::open(script(text)).await.expect("opens");
    let output = read_until(&mut events, ".").await;
    let child = output
        .split("child=")
        .nth(1)
        .and_then(|rest| rest.split('.').next())
        .expect("child id")
        .to_owned();
    (terminal, events, child)
}

/// Starts a program whose child leaves its process group, as a job a shell puts in its own group
/// does, and returns once it has.
async fn escaped() -> (Terminal, Receiver<TerminalEvent>, String) {
    let text = r#"perl -e 'use POSIX; setsid(); exec "sleep", "60"' & echo "child=$!."; wait"#;
    let (terminal, mut events) = Terminal::open(script(text)).await.expect("opens");
    let output = read_until(&mut events, ".").await;
    let child = output
        .split("child=")
        .nth(1)
        .and_then(|rest| rest.split('.').next())
        .expect("child id")
        .to_owned();
    for _ in 0..100 {
        let group = Command::new("ps")
            .args(["-o", "pgid=", "-p", &child])
            .output()
            .expect("ps")
            .stdout;
        if String::from_utf8_lossy(&group).trim() == child {
            return (terminal, events, child);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("process {child} did not leave the group");
}

/// Checks the process ended; if not, ends it so a failing test leaves nothing running.
async fn assert_gone(id: &str) {
    let gone = is_gone(id).await;
    if !gone {
        let _ = Command::new("kill").args(["-9", id]).status();
    }
    assert!(gone, "process {id} is still running");
}

#[tokio::test]
async fn starts_in_the_folder_and_reports_the_exit() {
    let dir: PathBuf = std::env::temp_dir().canonicalize().expect("exists");
    let mut config = script("pwd; exit 3");
    config.dir = dir.clone();

    let (_terminal, mut events) = Terminal::open(config).await.expect("opens");

    read_until(&mut events, &dir.display().to_string()).await;
    assert_eq!(exit_code(&mut events).await, 3);
}

#[tokio::test]
async fn passes_input_and_size_changes() {
    let text = r#"read name; echo "hello $name"; read go; stty size"#;
    let (terminal, mut events) = Terminal::open(script(text)).await.expect("opens");

    terminal.write(b"kira\n".to_vec()).await.expect("writes");
    read_until(&mut events, "hello kira").await;

    terminal
        .resize(Size {
            rows: 40,
            cols: 100,
        })
        .expect("resizes");
    terminal.write(b"\n".to_vec()).await.expect("writes");
    read_until(&mut events, "40 100").await;
}

#[tokio::test]
async fn runs_several_at_once() {
    let (first, mut from_first) = Terminal::open(script("read x; echo one-$x"))
        .await
        .expect("opens");
    let (second, mut from_second) = Terminal::open(script("read x; echo two-$x"))
        .await
        .expect("opens");

    second.write(b"b\n".to_vec()).await.expect("writes");
    first.write(b"a\n".to_vec()).await.expect("writes");

    read_until(&mut from_first, "one-a").await;
    read_until(&mut from_second, "two-b").await;
}

#[tokio::test]
async fn closing_ends_the_whole_process_tree() {
    let (terminal, mut events, child) = stubborn().await;

    terminal.close().await.expect("closes");

    exit_code(&mut events).await;
    assert!(is_gone(&child).await);
}

#[tokio::test]
async fn dropping_ends_the_whole_process_tree() {
    let (terminal, mut events, child) = stubborn().await;

    drop(terminal);

    exit_code(&mut events).await;
    assert!(is_gone(&child).await);
}

#[tokio::test]
async fn closing_ends_a_process_that_left_the_group() {
    let (terminal, mut events, child) = escaped().await;

    terminal.close().await.expect("closes");

    exit_code(&mut events).await;
    assert_gone(&child).await;
}

#[tokio::test]
async fn dropping_ends_a_process_that_left_the_group() {
    let (terminal, mut events, child) = escaped().await;

    drop(terminal);

    exit_code(&mut events).await;
    assert_gone(&child).await;
}

#[tokio::test]
async fn refuses_a_missing_folder() {
    let mut config = script("true");
    config.dir = "/no/such/folder".into();

    assert!(matches!(
        Terminal::open(config).await,
        Err(Error::NotADirectory(_))
    ));
}
