//! Session lifecycle against a shell script standing in for the CLI.

#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, time::Duration};

use kira_claude::ClaudeDriver;
use kira_core::{
    AgentDriver, AgentEvent, Error, Image, ModelId, PermissionDecision, PermissionMode, Prompt,
    QuestionReply, SessionConfig, ToolServer, UsageLimit,
};

/// Starts a long-lived grandchild, like a dev server run by the agent.
const SESSION: &str = r#"
sleep 60 &
echo $! > grandchild.pid
read -r message
echo '{"type":"system","subtype":"init","session_id":"abc"}'
echo '{"type":"result","subtype":"success"}'
wait
"#;

/// Like a subagent's shell: the grandchild leaves the CLI's process group.
const ESCAPED_SESSION: &str = r#"
perl -e 'use POSIX; setsid(); exec "sleep", "60"' &
echo $! > grandchild.pid
read -r message
echo '{"type":"system","subtype":"init","session_id":"abc"}'
echo '{"type":"result","subtype":"success"}'
wait
"#;

struct FakeCli {
    dir: PathBuf,
}

impl FakeCli {
    fn new(name: &str, auth_exit_code: u8, session: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kira-claude-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        let script =
            format!("#!/bin/sh\nif [ \"$1\" = auth ]; then exit {auth_exit_code}; fi\n{session}");
        let program = dir.join("claude");
        fs::write(&program, script).expect("script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
        Self { dir }
    }

    fn driver(&self) -> ClaudeDriver {
        ClaudeDriver::with_program(self.dir.join("claude"))
    }

    fn config(&self) -> SessionConfig {
        SessionConfig {
            working_dir: self.dir.clone(),
            model: ModelId::new("haiku"),
            permission_mode: PermissionMode::Ask,
            effort: None,
            spent_usd: 0.0,
            tools: None,
        }
    }

    fn grandchild(&self) -> libc::pid_t {
        fs::read_to_string(self.dir.join("grandchild.pid"))
            .expect("pid file")
            .trim()
            .parse()
            .expect("pid")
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

/// Guards the escape tests: the process must be running and outside the CLI's group.
async fn assert_alive_in_own_group(pid: libc::pid_t) {
    for _ in 0..100 {
        // SAFETY: `getpgid` only reads the group of a process.
        if unsafe { libc::getpgid(pid) } == pid {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("process {pid} did not leave the group");
}

#[tokio::test]
async fn stopping_ends_the_whole_process_tree() {
    let cli = FakeCli::new("stop", 0, SESSION);
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.handle.send(&"hi".into()).await.expect("sends");

    assert!(matches!(
        session.events.recv().await,
        Some(AgentEvent::Started { .. })
    ));
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));

    session.handle.stop().await.expect("stops");
    assert_dies(cli.grandchild()).await;
    assert_eq!(session.events.recv().await, None);
    assert!(matches!(
        session.handle.send(&"late".into()).await,
        Err(Error::SessionClosed)
    ));
}

#[tokio::test]
async fn dropping_the_handle_ends_the_whole_process_tree() {
    let cli = FakeCli::new("drop", 0, SESSION);
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.handle.send(&"hi".into()).await.expect("sends");
    session.events.recv().await.expect("the script is running");

    drop(session.handle);
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn reports_a_crash_with_its_error_output() {
    let cli = FakeCli::new("crash", 0, "echo 'it broke' >&2\nexit 3\n");
    let mut session = cli.driver().start(cli.config()).await.expect("starts");

    assert!(matches!(
        session.events.recv().await,
        Some(AgentEvent::Failed { message }) if message.contains("it broke")
    ));
    assert_eq!(session.events.recv().await, None);
}

#[tokio::test]
async fn ends_with_the_cli_even_if_a_child_keeps_its_output_open() {
    let cli = FakeCli::new(
        "open-output",
        0,
        "sleep 60 &\necho 'it broke' >&2\nexit 3\n",
    );
    let mut session = cli.driver().start(cli.config()).await.expect("starts");

    let ended = async {
        assert!(matches!(
            session.events.recv().await,
            Some(AgentEvent::Failed { .. })
        ));
        assert_eq!(session.events.recv().await, None);
    };
    tokio::time::timeout(Duration::from_secs(20), ended)
        .await
        .expect("does not wait for the child");
}

/// Asks for approval and saves whatever answer it gets.
const ASKS: &str = r#"
read -r message
echo '{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"touch a"}}}'
read -r answer
printf '%s' "$answer" > answer.json
echo '{"type":"result","subtype":"success"}'
read -r end
"#;

async fn answer_with(name: &str, decision: PermissionDecision) -> String {
    let cli = FakeCli::new(name, 0, ASKS);
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.handle.send(&"go".into()).await.expect("sends");
    let Some(AgentEvent::PermissionRequested { request }) = session.events.recv().await else {
        panic!("expected a permission request");
    };

    session
        .handle
        .respond(&request.id, decision)
        .await
        .expect("answers");
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));
    assert!(matches!(
        session.handle.respond(&request.id, decision).await,
        Err(Error::UnknownPermissionRequest)
    ));
    let answer = fs::read_to_string(cli.dir.join("answer.json")).expect("answer");
    session.handle.stop().await.expect("stops");
    answer
}

#[tokio::test]
async fn approving_sends_back_the_exact_input() {
    let answer = answer_with("allow", PermissionDecision::Allow).await;

    assert!(answer.contains(r#""behavior":"allow""#), "{answer}");
    assert!(answer.contains(r#""command":"touch a""#), "{answer}");
}

#[tokio::test]
async fn denying_never_sends_an_approval() {
    let answer = answer_with("deny", PermissionDecision::Deny).await;

    assert!(answer.contains(r#""behavior":"deny""#), "{answer}");
    assert!(!answer.contains("allow"), "{answer}");
}

#[tokio::test]
async fn sends_images_inside_the_message() {
    let cli = FakeCli::new(
        "images",
        0,
        r#"read -r message; printf '%s' "$message" > message.json; echo '{"type":"result","subtype":"success"}'; read -r end"#,
    );
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    let image = Image::new(b"GIF89a".to_vec()).expect("image");
    let prompt = Prompt::with_images("", vec![image]).expect("prompt");

    session.handle.send(&prompt).await.expect("sends");
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));

    let sent = fs::read_to_string(cli.dir.join("message.json")).expect("message");
    assert!(sent.contains(r#""media_type":"image/gif""#), "{sent}");
    assert!(sent.contains(r#""data":"R0lGODlh""#), "{sent}");
    assert!(!sent.contains(r#""type":"text""#), "{sent}");
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
async fn names_each_message_so_the_cli_can_say_when_it_was_read() {
    let cli = FakeCli::new(
        "names",
        0,
        r#"read -r message; printf '%s' "$message" > message.json; echo '{"type":"result","subtype":"success"}'; read -r end"#,
    );
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    let mut prompt: Prompt = "hi".into();
    prompt.id = Some(255);

    session.handle.send(&prompt).await.expect("sends");
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));

    let sent = fs::read_to_string(cli.dir.join("message.json")).expect("message");
    assert!(
        sent.contains(r#""uuid":"00000000-0000-4000-8000-0000000000ff""#),
        "{sent}"
    );
    assert!(sent.contains(r#""origin":{"kind":"human"}"#), "{sent}");
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
async fn lists_commands_without_sending_a_message() {
    let cli = FakeCli::new(
        "commands",
        0,
        r#"read -r request; printf '%s' "$request" > request.json
echo '{"type":"system","subtype":"hook"}'
echo '{"type":"control_response","response":{"subtype":"success","request_id":"kira-commands","response":{"account":{"email":"x"},"commands":[{"name":"review","description":"Review changes","argumentHint":"[file]"}]}}}'
read -r end"#,
    );

    let commands = cli.driver().commands(&cli.dir).await.expect("lists");

    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].name, "review");
    assert_eq!(commands[0].argument_hint, "[file]");
    let request = fs::read_to_string(cli.dir.join("request.json")).expect("request");
    assert!(request.contains("initialize"), "{request}");
}

#[tokio::test]
async fn names_models_with_the_version_the_cli_reports() {
    let cli = FakeCli::new(
        "models",
        0,
        r#"read -r request
echo '{"type":"control_response","response":{"subtype":"success","request_id":"kira-commands","response":{"models":[{"value":"default","displayName":"Default"},{"value":"opus","displayName":"Opus 9.1"},{"value":"claude-opus-9","displayName":"Opus 9"}]}}}'
read -r end"#,
    );

    let models = cli.driver().models().await.expect("models");

    let named: Vec<_> = models
        .iter()
        .map(|model| (model.id.as_str(), model.name.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            ("opus", "Opus 9.1"),
            ("sonnet", "Sonnet"),
            ("haiku", "Haiku"),
            ("fable", "Fable"),
        ]
    );
}

#[tokio::test]
async fn offers_the_aliases_when_the_cli_does_not_name_them() {
    let cli = FakeCli::new("unnamed-models", 0, "exit 1");

    let models = cli.driver().models().await.expect("models");

    assert_eq!(models.len(), 4);
    assert_eq!(models[0].name, "Opus");
}

#[tokio::test]
async fn reports_a_signed_out_cli() {
    let cli = FakeCli::new("signed-out", 1, "");

    assert!(matches!(
        cli.driver().start(cli.config()).await,
        Err(Error::NotAuthenticated { .. })
    ));
}

/// Uses the real CLI and the user's plan, so it only runs on request:
/// `cargo test -p kira-claude -- --ignored`
#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn talks_to_the_real_cli() {
    let cli = FakeCli::new("real", 0, "");
    let driver = ClaudeDriver::new();
    let mut session = driver.start(cli.config()).await.expect("starts");
    session
        .handle
        .send(&"Reply with the single word: ready".into())
        .await
        .expect("sends");

    let reply = tokio::time::timeout(Duration::from_secs(120), async {
        let mut reply = String::new();
        while let Some(event) = session.events.recv().await {
            match event {
                AgentEvent::Message { message } => reply.push_str(&message.text),
                AgentEvent::TurnCompleted => break,
                AgentEvent::Failed { message } => panic!("{message}"),
                _ => {}
            }
        }
        reply
    })
    .await
    .expect("answers in time");

    assert!(reply.to_lowercase().contains("ready"), "{reply}");
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
async fn stopping_ends_a_process_that_left_the_group() {
    let cli = FakeCli::new("escaped-stop", 0, ESCAPED_SESSION);
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.handle.send(&"hi".into()).await.expect("sends");
    assert_eq!(
        session
            .events
            .recv()
            .await
            .map(|e| matches!(e, AgentEvent::Started { .. })),
        Some(true)
    );
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));

    assert_alive_in_own_group(cli.grandchild()).await;
    session.handle.stop().await.expect("stops");
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn dropping_ends_a_process_that_left_the_group() {
    let cli = FakeCli::new("escaped-drop", 0, ESCAPED_SESSION);
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.handle.send(&"hi".into()).await.expect("sends");
    session.events.recv().await.expect("the script is running");
    session.events.recv().await.expect("the turn ends");

    assert_alive_in_own_group(cli.grandchild()).await;
    drop(session.handle);
    assert_dies(cli.grandchild()).await;
}

const QUESTIONS: &str = r#"
read -r message
echo '{"type":"control_request","request_id":"q1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Color?","options":[{"label":"Red"}]},{"question":"Size?","options":[]},{"question":"Fruits?","options":[],"multiSelect":true}]}}}'
read -r answer
printf '%s' "$answer" > answer.json
echo '{"type":"result","subtype":"success"}'
read -r end
"#;

async fn reply_with(name: &str, reply: QuestionReply) -> serde_json::Value {
    let cli = FakeCli::new(name, 0, QUESTIONS);
    let mut session = cli.driver().start(cli.config()).await.expect("starts");
    session.handle.send(&"go".into()).await.expect("sends");
    let Some(AgentEvent::QuestionsAsked { request }) = session.events.recv().await else {
        panic!("expected questions");
    };

    let answered = session.handle.answer(&request.id, &reply).await;
    answered.expect("answers");
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));
    assert!(matches!(
        session.handle.answer(&request.id, &reply).await,
        Err(Error::UnknownQuestionRequest)
    ));
    let answer = fs::read_to_string(cli.dir.join("answer.json")).expect("answer");
    session.handle.stop().await.expect("stops");
    let answer: serde_json::Value = serde_json::from_str(&answer).expect("json");
    assert_eq!(answer["response"]["request_id"], "q1");
    answer["response"]["response"].clone()
}

#[tokio::test]
async fn answers_reach_the_agent_by_question() {
    let answers = vec![
        vec!["Red".to_owned()],
        Vec::new(),
        vec!["Fig".to_owned(), "Pear".to_owned()],
    ];
    let sent = reply_with("questions", QuestionReply::Answered { answers }).await;

    assert_eq!(sent["behavior"], "allow");
    assert_eq!(
        sent["updatedInput"]["answers"],
        serde_json::json!({ "Color?": "Red", "Fruits?": "Fig, Pear" })
    );
    assert_eq!(sent["updatedInput"]["questions"][0]["question"], "Color?");
}

#[tokio::test]
async fn declining_to_answer_lets_the_agent_go_on() {
    let sent = reply_with("declined", QuestionReply::Declined).await;

    assert_eq!(sent["behavior"], "deny");
}

/// Notes how it was started and what it was told, and answers about the tools.
const WITH_TOOLS: &str = r#"
echo "$@" > arguments
env > environment
read -r tools
echo "$tools" > tools.json
echo '{"type":"control_response","response":{"subtype":"success","request_id":"kira-tools","response":{"added":["kira"]}}}'
read -r message
echo '{"type":"result","subtype":"success"}'
wait
"#;

#[tokio::test]
async fn adds_the_tools_of_kira_through_the_input_only() {
    let cli = FakeCli::new("tools", 0, WITH_TOOLS);
    let mut config = cli.config();
    config.tools = Some(ToolServer {
        url: "http://127.0.0.1:1/mcp".into(),
        token: "secret-token".into(),
    });
    let mut session = cli.driver().start(config).await.expect("starts");
    // Told before any message.
    let told = fs::read_to_string(cli.dir.join("tools.json")).expect("told");
    let told: serde_json::Value = serde_json::from_str(&told).expect("JSON");
    assert_eq!(told["request"]["subtype"], "mcp_set_servers");
    let server = &told["request"]["servers"]["kira"];
    assert_eq!(server["url"], "http://127.0.0.1:1/mcp");
    assert_eq!(server["headers"]["Authorization"], "Bearer secret-token");
    for file in ["arguments", "environment"] {
        let seen = fs::read_to_string(cli.dir.join(file)).expect("file");
        assert!(!seen.contains("secret-token"), "in the {file}");
    }

    session.handle.send(&"hi".into()).await.expect("sends");
    assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));
    session.handle.stop().await.expect("stops");
}

/// Answers the request it gets with `answer`, once the grandchild runs.
fn answering(name: &str, answer: &str) -> FakeCli {
    let script = format!(
        r#"sleep 60 &
echo $! > "$(dirname "$0")/grandchild.pid"
read -r request
printf '%s' "$request" > "$(dirname "$0")/request.json"
echo '{{"type":"control_response","response":{{"request_id":"kira-commands",{answer}}}}}'
wait
"#
    );
    FakeCli::new(name, 0, &script)
}

#[tokio::test]
async fn reads_the_limits_without_a_message() {
    let cli = answering(
        "limits",
        r#""subtype":"success","response":{"rate_limits_available":true,"rate_limits":{"five_hour":{"utilization":25,"resets_at":null}}}"#,
    );
    let limits = cli.driver().limits().await.expect("limits");
    let expected = UsageLimit {
        window_minutes: 300,
        used_percent: 25.0,
        resets_at: None,
    };
    assert_eq!(limits, [expected]);
    let request = fs::read_to_string(cli.dir.join("request.json")).expect("request");
    assert!(request.contains("get_usage"), "{request}");
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn fails_at_once_if_the_cli_cannot_say_the_limits() {
    let cli = answering(
        "old-limits",
        r#""subtype":"error","error":"Unsupported request""#,
    );
    let limits = cli.driver().limits().await;
    assert!(matches!(limits, Err(Error::Protocol(why)) if why == "Unsupported request"));
}

#[tokio::test]
async fn writes_a_title_that_the_cli_does_not_save() {
    let cli = answering(
        "title",
        r#""subtype":"success","response":{"title":"Fix the login"}"#,
    );
    let title = cli.driver().title("fix \"it\"").await.expect("title");
    assert_eq!(title.as_deref(), Some("Fix the login"));
    let request = fs::read_to_string(cli.dir.join("request.json")).expect("request");
    assert!(request.contains("generate_session_title"), "{request}");
    assert!(request.contains(r#""persist":false"#), "{request}");
    assert_dies(cli.grandchild()).await;
}

#[tokio::test]
async fn a_model_can_give_no_title() {
    let cli = answering(
        "no-title",
        r#""subtype":"success","response":{"title":null}"#,
    );
    assert_eq!(cli.driver().title("hi").await.expect("answers"), None);
}
