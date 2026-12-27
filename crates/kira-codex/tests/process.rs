//! Session lifecycle against a shell script standing in for the CLI.

#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, time::Duration};

use kira_codex::CodexDriver;
use kira_core::{
    AgentDriver, AgentEvent, Effort, Error, Image, ModelId, PermissionDecision, PermissionMode,
    Prompt, ResumeToken, SessionConfig, ToolServer, UsageLimit,
};

/// Answers like the real CLI, writing down what it gets.
const SERVER: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$@" > arguments
env > environment
sleep 60 &
echo $! > grandchild.pid
answer() { echo "{\"id\":$id,\"result\":$1}"; }
notify() { echo "{\"method\":\"$1\",\"params\":$2}"; }
while read -r line; do
  printf '%s\n' "$line" >> received.jsonl
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\),"method".*/\1/p')
  case "$line" in
    *'"method":"initialize"'*) answer '{}' ;;
    *'"method":"account/read"'*) answer "$ACCOUNT" ;;
    *'"method":"account/rateLimits/read"'*)
      answer '{"rateLimits":{"primary":{"usedPercent":3,"windowDurationMins":300,"resetsAt":9}}}' ;;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*) answer "$THREAD" ;;
    *'"method":"thread/inject_items"'*) answer '{}' ;;
    *'"method":"skills/list"'*)
      answer '{"data":[{"skills":[{"name":"hello","path":"/s/SKILL.md","description":"Greets","enabled":true},{"name":"off","path":"/o","enabled":false}]}]}' ;;
    *'"method":"model/list"'*'"cursor":null'*)
      answer '{"data":[{"model":"m1","displayName":"One","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"ultra"}]},{"model":"m2","displayName":"Two","hidden":true}],"nextCursor":"next"}' ;;
    *'"method":"model/list"'*'"cursor":"next"'*)
      answer '{"data":[{"model":"m3","displayName":"Three"}],"nextCursor":null}' ;;
    *'"method":"turn/start"'*)
      answer '{}'
      echo '{"id":0,"method":"item/commandExecution/requestApproval","params":{"threadId":"th","itemId":"c","command":"touch a"}}' ;;
    *'"result"'*) notify turn/completed '{"threadId":"th","turn":{"id":"t","status":"completed"}}' ;;
  esac
done
"#;

const SIGNED_IN: &str = r#"{"account":{"type":"chatgpt"},"requiresOpenaiAuth":true}"#;

fn thread(policy: &str, sandbox: &str) -> String {
    format!(
        r#"{{"thread":{{"id":"th"}},"approvalPolicy":"{policy}","approvalsReviewer":"user","sandbox":{{"type":"{sandbox}"}}}}"#
    )
}

struct FakeCli {
    dir: PathBuf,
}

impl FakeCli {
    fn new(name: &str) -> Self {
        Self::answering(name, SIGNED_IN, &thread("on-request", "readOnly"))
    }

    fn answering(name: &str, account: &str, thread: &str) -> Self {
        let answers = format!("ACCOUNT='{account}'\nTHREAD='{thread}'\nsleep 60 &\n");
        Self::running(name, &SERVER.replacen("sleep 60 &\n", &answers, 1))
    }

    fn running(name: &str, script: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kira-codex-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        let program = dir.join("codex");
        fs::write(&program, script).expect("script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
        Self { dir }
    }

    fn driver(&self) -> CodexDriver {
        CodexDriver::with_program(self.dir.join("codex"))
    }

    fn config(&self) -> SessionConfig {
        SessionConfig {
            working_dir: self.dir.clone(),
            model: ModelId::new("m1"),
            permission_mode: PermissionMode::Ask,
            effort: Some(Effort::Low),
            spent_usd: 0.0,
            tools: None,
        }
    }

    fn received(&self) -> String {
        fs::read_to_string(self.dir.join("received.jsonl")).unwrap_or_default()
    }

    fn grandchild(&self) -> libc::pid_t {
        let pid = fs::read_to_string(self.dir.join("grandchild.pid")).expect("pid file");
        pid.trim().parse().expect("pid")
    }
}

impl Drop for FakeCli {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

async fn assert_dies(pid: libc::pid_t) {
    for _ in 0..100 {
        // SAFETY: signal 0 only checks whether the process exists.
        if unsafe { libc::kill(pid, 0) } != 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("process {pid} is still running");
}

#[tokio::test]
async fn asks_the_user_and_sends_the_answer() {
    let cli = FakeCli::new("answer");
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    assert!(matches!(
        session.events.recv().await,
        Some(AgentEvent::Limits { limits }) if limits[0].resets_at == Some(9000)
    ));

    let mut prompt = Prompt::with_images(
        "/hello you",
        vec![Image::new(b"GIF89a".to_vec()).expect("image")],
    )
    .expect("prompt");
    prompt.id = Some(5);
    session.handle.send(&prompt).await.expect("sends");
    let Some(AgentEvent::PermissionRequested { request }) = session.events.recv().await else {
        panic!("expected a permission request");
    };
    let deny = PermissionDecision::Deny;
    session
        .handle
        .respond(&request.id, deny)
        .await
        .expect("answers");
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));
    assert!(matches!(
        session.handle.respond(&request.id, deny).await,
        Err(Error::UnknownPermissionRequest)
    ));

    let received = cli.received();
    for sent in [
        r#""sandbox":"read-only""#,
        r#""approvalPolicy":"on-request""#,
        r#""model_reasoning_effort":"low""#,
        r#""text":"$hello you""#,
        r#""path":"/s/SKILL.md""#,
        r#""url":"data:image/gif;base64,R0lGODlh""#,
        r#""clientUserMessageId":"kira-5""#,
        r#""decision":"decline""#,
    ] {
        assert!(received.contains(sent), "{sent} not in {received}");
    }
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
async fn stopping_or_dropping_ends_the_whole_process_tree() {
    let cli = FakeCli::new("stop");
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.events.recv().await.expect("limits");
    session.handle.stop().await.expect("stops");
    session.handle.stop().await.expect("stopping twice is fine");
    assert_dies(cli.grandchild()).await;
    assert_eq!(session.events.recv().await, None);
    assert!(matches!(
        session.handle.send(&"late".into()).await,
        Err(Error::SessionClosed)
    ));

    let session = cli.driver().start(cli.config()).await.expect("starts");
    let grandchild = cli.grandchild();
    drop(session.handle);
    assert_dies(grandchild).await;
}

#[tokio::test]
async fn resumes_the_given_conversation() {
    let cli = FakeCli::new("resume");
    let token = ResumeToken::new("th");
    let resumed = cli.driver().resume(token, cli.config()).await;
    resumed
        .expect("resumes")
        .handle
        .stop()
        .await
        .expect("stops");

    let received = cli.received();
    assert!(
        received.contains(r#""method":"thread/resume""#),
        "{received}"
    );
    assert!(received.contains(r#""threadId":"th""#), "{received}");
}

#[tokio::test]
async fn does_not_run_with_more_freedom_than_chosen() {
    for (name, thread) in [
        ("sandbox", thread("on-request", "dangerFullAccess")),
        ("policy", thread("never", "readOnly")),
    ] {
        let cli = FakeCli::answering(name, SIGNED_IN, &thread);
        assert!(matches!(
            cli.driver().start(cli.config()).await,
            Err(Error::UnsupportedPermissionMode(PermissionMode::Ask))
        ));
        assert_dies(cli.grandchild()).await;
    }
}

#[tokio::test]
async fn reports_a_signed_out_cli() {
    let account = r#"{"account":null,"requiresOpenaiAuth":true}"#;
    let cli = FakeCli::answering("signed-out", account, "{}");

    assert!(matches!(
        cli.driver().start(cli.config()).await,
        Err(Error::NotAuthenticated { .. })
    ));
}

#[tokio::test]
async fn reports_why_the_cli_did_not_start_or_ended() {
    let old = FakeCli::running("old", "#!/bin/sh\necho 'unknown command' >&2\nexit 2\n");
    assert!(matches!(
        old.driver().start(old.config()).await,
        Err(Error::Protocol(message)) if message.contains("unknown command")
    ));

    let crash = SERVER.replace(
        "answer '{}'\n      echo",
        "echo 'it broke' >&2; exit 3\n      echo",
    );
    let answers = format!(
        "#!/bin/sh\nACCOUNT='{SIGNED_IN}'\nTHREAD='{}'\n",
        thread("on-request", "readOnly")
    );
    let cli = FakeCli::running("crash", &crash.replacen("#!/bin/sh\n", &answers, 1));
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.events.recv().await.expect("limits");
    assert!(session.handle.send(&"hi".into()).await.is_err());
    assert!(matches!(
        session.events.recv().await,
        Some(AgentEvent::Failed { message }) if message.contains("it broke")
    ));
    assert_eq!(session.events.recv().await, None);
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn lists_models_and_commands() {
    let cli = FakeCli::new("catalog");
    let models = cli.driver().models().await.expect("models");
    let names: Vec<_> = models.iter().map(|model| model.id.as_str()).collect();
    assert_eq!(names, ["m1", "m3"]);
    // Kira has no such thing as "ultra".
    assert_eq!(models[0].efforts, [Effort::Low]);

    let commands = cli.driver().commands(&cli.dir).await.expect("commands");
    let names: Vec<_> = commands
        .iter()
        .map(|command| command.name.as_str())
        .collect();
    assert_eq!(names, ["compact", "hello"]);
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn reads_the_limits_without_a_conversation() {
    let cli = FakeCli::new("limits");
    let limits = cli.driver().limits().await.expect("limits");
    let expected = UsageLimit {
        window_minutes: 300,
        used_percent: 3.0,
        resets_at: Some(9000),
    };
    assert_eq!(limits, [expected]);
    assert!(!cli.received().contains("thread/"));
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn adds_the_tools_of_kira_through_the_input_only() {
    let cli = FakeCli::new("tools");
    let mut config = cli.config();
    config.tools = Some(ToolServer {
        url: "http://127.0.0.1:1/mcp".into(),
        token: "secret-token".into(),
    });
    let driver = cli.driver();
    let started = driver.start(config.clone()).await.expect("starts");
    started.handle.stop().await.expect("stops");
    let resumed = driver.resume(ResumeToken::new("th"), config).await;
    let resumed = resumed.expect("resumes");
    resumed.handle.stop().await.expect("stops");

    let received = cli.received();
    let opened: Vec<serde_json::Value> = received
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(|sent: &serde_json::Value| {
            matches!(
                sent["method"].as_str(),
                Some("thread/start" | "thread/resume")
            )
        })
        .collect();
    assert_eq!(opened.len(), 2);
    for sent in opened {
        let server = &sent["params"]["config"]["mcp_servers.kira"];
        assert_eq!(server["url"], "http://127.0.0.1:1/mcp");
        assert_eq!(
            server["http_headers"]["Authorization"],
            "Bearer secret-token"
        );
    }
    for file in ["arguments", "environment"] {
        let seen = fs::read_to_string(cli.dir.join(file)).expect("file");
        assert!(!seen.contains("secret-token"), "in the {file}");
    }
}

/// A server whose turns say `events`, with a small model among the others.
fn titling(name: &str, events: &str) -> FakeCli {
    let start = SERVER.find("      answer '{}'\n      echo").expect("turn");
    let end = start + SERVER[start..].find(";;").expect("end of the turn");
    let script = format!(
        "{}      answer '{{}}'\n{events}\n{}",
        &SERVER[..start],
        &SERVER[end..]
    )
    .replacen(
        "sleep 60 &\n",
        "THREAD='{\"thread\":{\"id\":\"th\"}}'\nsleep 60 &\n",
        1,
    )
    .replace(r#""model":"m3""#, r#""model":"m3-luna""#);
    FakeCli::running(name, &script)
}

#[tokio::test]
async fn writes_a_title_in_a_conversation_that_is_not_saved() {
    let cli = titling(
        "title",
        r#"      notify item/completed '{"threadId":"th","turnId":"t","item":{"type":"agentMessage","id":"a","text":"Thinking"}}'
      notify item/completed '{"threadId":"th","turnId":"t","item":{"type":"agentMessage","id":"b","text":"{\"title\":\"Fix the login\"}"}}'"#,
    );
    let title = cli.driver().title("fix it").await.expect("title");
    assert_eq!(title.as_deref(), Some("Fix the login"));
    let received = cli.received();
    let start = received
        .lines()
        .find(|line| line.contains("thread/start"))
        .expect("a conversation");
    for part in [
        r#""ephemeral":true"#,
        r#""approvalPolicy":"never""#,
        r#""sandbox":"read-only""#,
        r#""model":"m3-luna""#,
    ] {
        assert!(start.contains(part), "{start}");
    }
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn a_turn_can_end_without_a_title() {
    let end = |status: &str| {
        format!(
            r#"      notify turn/completed '{{"threadId":"th","turn":{{"id":"t","status":"{status}","error":{{"message":"No usage left"}}}}}}'"#
        )
    };
    let cli = titling("no-title", &end("completed"));
    assert_eq!(cli.driver().title("hi").await.expect("answers"), None);
    let cli = titling("failed-title", &end("failed"));
    let failed = cli.driver().title("hi").await;
    assert!(matches!(failed, Err(Error::Protocol(why)) if why == "No usage left"));
}
