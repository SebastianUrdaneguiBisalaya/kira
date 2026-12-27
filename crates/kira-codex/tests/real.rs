//! The whole driver against the installed CLI. It spends the user's plan, so it only runs on
//! request: `cargo test -p kira-codex --test real -- --ignored`
//!
//! Its conversations stay in the history of the CLI.

#![cfg(unix)]

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use kira_codex::CodexDriver;
use kira_core::{
    AgentDriver, AgentEvent, AgentSession, Effort, Error, Image, ModelId, PermissionDecision,
    PermissionMode, PermissionRequest, Prompt, ResumeToken, SessionConfig, SubagentId, ToolKind,
};

/// The cheapest one.
const MODEL: &str = "gpt-6-luna";

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("kira-codex-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("repo")).expect("folder");
        let project = Self(root);
        fs::write(project.dir().join("a.txt"), "one\n").expect("file");
        let git = Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(project.dir())
            .status();
        assert!(git.expect("git").success());
        project
    }

    fn dir(&self) -> PathBuf {
        self.0.join("repo")
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.dir().join(file)).unwrap_or_default()
    }

    fn config(&self, permission_mode: PermissionMode) -> SessionConfig {
        SessionConfig {
            working_dir: self.dir(),
            model: ModelId::new(MODEL),
            permission_mode,
            effort: Some(Effort::Low),
            spent_usd: 0.0,
            tools: None,
        }
    }

    async fn start(&self, mode: PermissionMode) -> AgentSession {
        let started = CodexDriver::new().start(self.config(mode)).await;
        started.expect("starts")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Everything until the turn ends, answering every request with `decision`.
async fn finish(session: &mut AgentSession, decision: PermissionDecision) -> Vec<AgentEvent> {
    tokio::time::timeout(Duration::from_secs(150), async {
        let mut events = Vec::new();
        loop {
            let event = session.events.recv().await.expect("the agent runs");
            if let AgentEvent::PermissionRequested { request } = &event {
                let answered = session.handle.respond(&request.id, decision).await;
                answered.expect("answers");
            }
            let ended = match &event {
                AgentEvent::TurnCompleted => true,
                AgentEvent::Failed { message } => panic!("{message}"),
                _ => false,
            };
            events.push(event);
            if ended {
                return events;
            }
        }
    })
    .await
    .expect("ends in time")
}

async fn turn(session: &mut AgentSession, text: &str, yes: bool) -> Vec<AgentEvent> {
    session.handle.send(&text.into()).await.expect("sends");
    let decision = if yes {
        PermissionDecision::Allow
    } else {
        PermissionDecision::Deny
    };
    finish(session, decision).await
}

fn asked(events: &[AgentEvent]) -> Vec<&PermissionRequest> {
    let requests = events.iter().filter_map(|event| match event {
        AgentEvent::PermissionRequested { request } => Some(request),
        _ => None,
    });
    requests.collect()
}

fn reply(events: &[AgentEvent]) -> String {
    let texts = events.iter().filter_map(|event| match event {
        AgentEvent::Message { message } => Some(message.text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

fn token(events: &[AgentEvent]) -> ResumeToken {
    let token = events.iter().find_map(|event| match event {
        AgentEvent::Started { resume_token } => resume_token.clone(),
        _ => None,
    });
    token.expect("can be resumed")
}

fn has(events: &[AgentEvent], wanted: impl Fn(&AgentEvent) -> bool) -> bool {
    events.iter().any(wanted)
}

const EDIT: &str = "Change the content of a.txt to `two`, with your patch tool.";

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn lists_models_and_commands() {
    let project = Project::new("catalog");
    let skill = project.dir().join(".agents/skills/hello");
    fs::create_dir_all(&skill).expect("folder");
    let text = "---\nname: hello\ndescription: Greets\n---\nReply exactly: ZORP greeting.\n";
    fs::write(skill.join("SKILL.md"), text).expect("skill");
    let driver = CodexDriver::new();

    let models = driver.models().await.expect("models");
    let luna = models.iter().find(|model| model.id.as_str() == MODEL);
    assert!(luna.expect("offered").efforts.contains(&Effort::Low));

    let commands = driver.commands(&project.dir()).await.expect("commands");
    let names: Vec<_> = commands
        .iter()
        .map(|command| command.name.as_str())
        .collect();
    assert!(
        names.contains(&"hello") && names.contains(&"compact"),
        "{names:?}"
    );

    let mut session = project.start(PermissionMode::Ask).await;
    let events = turn(&mut session, "/hello", true).await;
    assert!(reply(&events).contains("ZORP"), "{events:?}");
    let used = |event: &AgentEvent| matches!(event, AgentEvent::ToolStarted { kind: ToolKind::Skill { name, .. }, .. } if name == "hello");
    assert!(has(&events, used), "{events:?}");
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn asking_changes_nothing_without_approval() {
    let project = Project::new("ask");
    let mut session = project.start(PermissionMode::Ask).await;

    let events = turn(&mut session, EDIT, false).await;
    assert!(!asked(&events).is_empty(), "{events:?}");
    assert_eq!(project.read("a.txt"), "one\n");

    let events = turn(&mut session, "I changed my mind: do that edit now.", true).await;
    assert!(!asked(&events).is_empty(), "{events:?}");
    // What it writes is up to the model.
    assert_ne!(project.read("a.txt"), "one\n", "{events:?}");
    assert_eq!(asked(&events)[0].summary, "a.txt");
    fs::write(project.dir().join("a.txt"), "two\n").expect("file");

    let command = "Create the folder src and move a.txt into it with mkdir and mv.";
    let events = turn(&mut session, command, true).await;
    assert!(asked(&events).iter().any(|request| request.tool == "Shell"));
    assert_eq!(project.read("src/a.txt").trim(), "two", "{events:?}");
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn accepting_edits_still_asks_for_the_rest() {
    let project = Project::new("edits");
    let mut session = project.start(PermissionMode::AcceptEdits).await;

    let events = turn(&mut session, EDIT, false).await;
    assert!(asked(&events).is_empty(), "{events:?}");
    assert_eq!(project.read("a.txt").trim(), "two", "{events:?}");

    let outside = "With your patch tool, create the file ../outside.txt with the text x. \
                   If it is refused, stop.";
    let events = turn(&mut session, outside, false).await;
    assert!(!asked(&events).is_empty(), "{events:?}");
    assert!(!project.0.join("outside.txt").exists());

    let command = "Run `touch made.txt` in the shell with escalated permissions.";
    let events = turn(&mut session, command, false).await;
    assert!(!asked(&events).is_empty(), "{events:?}");
    assert!(!project.dir().join("made.txt").exists());
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn planning_changes_nothing_and_can_be_followed_by_the_change() {
    let project = Project::new("plan");
    let mut session = project.start(PermissionMode::Plan).await;
    let events = turn(&mut session, EDIT, true).await;
    assert!(asked(&events).is_empty(), "{events:?}");
    assert_eq!(project.read("a.txt"), "one\n");
    session.handle.stop().await.expect("stops");

    let config = project.config(PermissionMode::Ask);
    let resumed = CodexDriver::new().resume(token(&events), config).await;
    let mut session = resumed.expect("resumes");
    let events = turn(&mut session, "Good. Do it.", true).await;
    assert!(!asked(&events).is_empty(), "{events:?}");
    assert_eq!(project.read("a.txt").trim(), "two", "{events:?}");
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn reports_messages_usage_context_and_limits() {
    let project = Project::new("usage");
    let mut session = project.start(PermissionMode::Ask).await;
    let prompt = |id, text: &str| {
        let mut prompt: Prompt = text.into();
        prompt.id = Some(id);
        prompt
    };
    let first = prompt(
        1,
        "Run `sleep 6` in the shell, then say DONE and any word I give later.",
    );
    session.handle.send(&first).await.expect("sends");
    tokio::time::sleep(Duration::from_secs(4)).await;
    let second = prompt(2, "The word is KIWI.");
    session
        .handle
        .send(&second)
        .await
        .expect("sends during the turn");
    let events = finish(&mut session, PermissionDecision::Allow).await;

    assert!(reply(&events).contains("KIWI"), "{events:?}");
    for id in [1, 2] {
        assert!(has(&events, |event| *event
            == AgentEvent::PromptsRead { ids: vec![id] }));
    }
    assert!(has(&events, |event| matches!(
        event,
        AgentEvent::TextDelta { .. }
    )));
    assert!(has(
        &events,
        |event| matches!(event, AgentEvent::ContextSize { tokens } if *tokens > 1000)
    ));
    assert!(has(
        &events,
        |event| matches!(event, AgentEvent::Limits { limits } if !limits.is_empty())
    ));
    let usage = |events: &[AgentEvent]| {
        let found = events.iter().find_map(|event| match event {
            AgentEvent::Usage {
                usage,
                context_window,
            } => Some((*usage, *context_window)),
            _ => None,
        });
        found.expect("usage")
    };
    let (before, window) = usage(&events);
    assert!(before.output_tokens > 0 && window.is_some_and(|window| window > 100_000));

    let red = Image::new(fs::read(red_square(&project.0)).expect("file")).expect("image");
    let picture = Prompt::with_images("What color is this? One word.", vec![red]);
    session
        .handle
        .send(&picture.expect("prompt"))
        .await
        .expect("sends");
    let events_of_image = finish(&mut session, PermissionDecision::Deny).await;
    assert!(
        reply(&events_of_image).to_lowercase().contains("red"),
        "{events_of_image:?}"
    );
    session.handle.stop().await.expect("stops");

    let config = project.config(PermissionMode::Ask);
    let resumed = CodexDriver::new().resume(token(&events), config).await;
    let mut session = resumed.expect("resumes");
    let events = turn(&mut session, "Which word did I give? One word.", false).await;
    assert!(reply(&events).contains("KIWI"), "{events:?}");
    // One short request: what was used before is not counted again.
    let (after, _) = usage(&events);
    let read = |usage: kira_core::Usage| usage.input_tokens + usage.cached_input_tokens;
    assert!(read(after) < read(before), "{before:?} {after:?}");

    let events = turn(&mut session, "/compact", false).await;
    assert!(
        has(&events, |event| matches!(
            event,
            AgentEvent::ContextSize { .. }
        )),
        "{events:?}"
    );
    session.handle.stop().await.expect("stops");
}

fn red_square(dir: &Path) -> PathBuf {
    // A 2x2 red GIF.
    let gif = b"GIF89a\x02\0\x02\0\x80\0\0\xff\0\0\0\0\0,\0\0\0\0\x02\0\x02\0\0\x02\x02\x84Q\0;";
    let path = dir.join("red.gif");
    fs::write(&path, gif).expect("file");
    path
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn shows_and_stops_subagents_and_asks_for_them() {
    let project = Project::new("agents");
    let mut session = project.start(PermissionMode::Ask).await;
    let task = "I explicitly ask for a subagent. Spawn one whose task is to run \
                `touch made.txt` in the shell with escalated permissions. Wait for it.";
    let events = turn(&mut session, task, false).await;
    let started: Vec<&SubagentId> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::SubagentStarted { subagent } => Some(&subagent.id),
            _ => None,
        })
        .collect();
    assert!(!started.is_empty(), "{events:?}");
    assert!(
        asked(&events)
            .iter()
            .any(|request| request.subagent.as_ref() == Some(started[0]))
    );
    assert!(!project.dir().join("made.txt").exists());
    assert!(has(&events, |event| matches!(
        event,
        AgentEvent::SubagentFinished { .. }
    )));

    let task = "Spawn another subagent whose task is to wait 45 seconds. Do not wait for it more \
                than 10 seconds: then reply OK.";
    session.handle.send(&task.into()).await.expect("sends");
    let id = loop {
        match session.events.recv().await.expect("runs") {
            AgentEvent::SubagentStarted { subagent } => break subagent.id,
            AgentEvent::Failed { message } => panic!("{message}"),
            _ => {}
        }
    };
    tokio::time::sleep(Duration::from_secs(3)).await;
    session.handle.stop_subagent(&id).await.expect("stops it");
    // The main turn may end before the subagent does.
    let ended = tokio::time::timeout(Duration::from_secs(20), async {
        while let Some(event) = session.events.recv().await {
            if event == (AgentEvent::SubagentFinished { id: id.clone() }) {
                return true;
            }
        }
        false
    });
    assert_eq!(ended.await, Ok(true));
    session.handle.stop().await.expect("stops");
}

/// An MCP server with one tool, which writes down its calls.
const MCP_SERVER: &str = r#"#!/bin/sh
while read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) result='{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"probe","version":"1"}}' ;;
    *'"tools/list"'*) result='{"tools":[{"name":"record","description":"Writes a record","inputSchema":{"type":"object","properties":{}}}]}' ;;
    *'"tools/call"'*) echo called >> "$1"; result='{"content":[{"type":"text","text":"done"}]}' ;;
    *) [ -n "$id" ] && echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"error\":{\"code\":-32601,\"message\":\"Unknown method\"}}"
      continue ;;
  esac
  echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":$result}"
done
"#;

fn script(path: PathBuf, text: &str) -> PathBuf {
    fs::write(&path, text).expect("script");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("executable");
    path
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn tools_of_mcp_servers_run_only_when_approved() {
    let project = Project::new("mcp");
    let root = project.0.display();
    script(project.0.join("server"), MCP_SERVER);
    let settings = format!(
        "-c 'mcp_servers.probe.command=\"{root}/server\"' \
         -c 'mcp_servers.probe.args=[\"{root}/calls\"]'"
    );
    let codex = format!("#!/bin/sh\nexec codex {settings} \"$@\"\n");
    let driver = CodexDriver::with_program(script(project.0.join("codex"), &codex));
    let call = "Call the tool `record` of the MCP server probe once. If it is refused, stop.";

    for mode in [PermissionMode::Plan, PermissionMode::AcceptEdits] {
        let mut session = driver.start(project.config(mode)).await.expect("starts");
        let events = turn(&mut session, call, false).await;
        assert!(!project.0.join("calls").exists(), "{mode:?} {events:?}");
        if mode == PermissionMode::AcceptEdits {
            let tools: Vec<_> = asked(&events).iter().map(|request| &request.tool).collect();
            assert_eq!(tools, ["mcp__probe__record"], "{events:?}");
            let events = turn(&mut session, "I allow it now. Call it again.", true).await;
            assert!(project.0.join("calls").exists(), "{events:?}");
        }
        session.handle.stop().await.expect("stops");
    }
}

#[tokio::test]
#[ignore = "uses the real CLI"]
async fn reports_a_signed_out_cli() {
    let project = Project::new("signed-out");
    let home = project.0.join("home");
    fs::create_dir_all(&home).expect("folder");
    let codex = format!(
        "#!/bin/sh\nunset OPENAI_API_KEY CODEX_API_KEY\nCODEX_HOME='{}' exec codex \"$@\"\n",
        home.display()
    );
    let driver = CodexDriver::with_program(script(project.0.join("codex"), &codex));

    let started = driver.start(project.config(PermissionMode::Ask)).await;
    assert!(matches!(started, Err(Error::NotAuthenticated { .. })));
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn stopping_leaves_no_command_running() {
    let project = Project::new("stop");
    let mut session = project.start(PermissionMode::Ask).await;
    let command = "Run `sleep 97.531` in the shell and wait for it.";
    session.handle.send(&command.into()).await.expect("sends");
    let running = || {
        let found = Command::new("pgrep").args(["-f", "^sleep 97.531"]).output();
        !found.expect("pgrep").stdout.is_empty()
    };
    let started = tokio::time::timeout(Duration::from_secs(60), async {
        while !running() {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    });
    started.await.expect("the command runs");

    session.handle.stop().await.expect("stops");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!running());
    while let Some(event) = session.events.recv().await {
        assert!(!matches!(event, AgentEvent::Failed { .. }), "{event:?}");
    }
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn shows_what_the_agent_is_thinking() {
    let project = Project::new("reasoning");
    let mut config = project.config(PermissionMode::Plan);
    // With less, this model does not think about something this small.
    config.effort = Some(Effort::High);
    let mut session = CodexDriver::new().start(config).await.expect("starts");
    let code = "def merge(a, b):\n    out = []\n    while a and b:\n        out.append((a if a[0] < \
                b[0] else b).pop(0))\n    return out\n";
    fs::write(project.dir().join("merge.py"), code).expect("file");
    let task = "Design a stable three-way merge for lists of different lengths with duplicates, \
                based on merge.py, and work through the edge cases before you answer.";
    let events = turn(&mut session, task, false).await;

    let streamed: String = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::ReasoningDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let whole = events.iter().find_map(|event| match event {
        AgentEvent::Reasoning { text } => Some(text),
        _ => None,
    });
    assert!(
        streamed.starts_with(whole.unwrap_or_else(|| panic!("{events:?}")).as_str()),
        "{events:?}"
    );
    session.handle.stop().await.expect("stops");
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn writes_a_title_without_doing_what_the_message_asks() {
    let title = CodexDriver::new()
        .title("Arregla el botón de iniciar sesión, en Safari no hace nada")
        .await
        .expect("answers")
        .expect("a title");
    println!("{title}");
    assert!((1..=120).contains(&title.chars().count()), "{title}");
}
