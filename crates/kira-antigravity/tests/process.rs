//! Whole sessions against a shell script that repeats what the real CLI said.
//!
//! The fixtures are recordings of `agy acp` 1.6.4 from the first message on, without what
//! identifies the user or the computer. A line that starts with `>` was sent to the CLI.

#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, time::Duration};

use kira_antigravity::AntigravityDriver;
use kira_core::{
    AgentDriver, AgentEvent, AgentSession, Effort, Error, Image, ModelId, PermissionDecision,
    PermissionMode, PermissionRequest, Prompt, QuestionReply, ResumeToken, SessionConfig, ToolKind,
    ToolServer, Usage, UsageLimit,
};

/// Answers the requests that open a session and then repeats the recording.
const SERVER: &str = r##"#!/bin/sh
cd "$(dirname "$0")"
if [ "$1" = usage ]; then cat usage.json; exit; fi
echo "$@" > arguments
env > environment
sleep 60 &
echo $! > grandchild.pid
receive() {
  read -r line || exit 0
  printf '%s\n' "$line" >> received.jsonl
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\),.*/\1/p')
}
answer() { echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":$1}"; }
fail() { echo "{\"jsonrpc\":\"2.0\",\"id\":$id,\"error\":{\"code\":$1,\"message\":\"$2\"}}"; }
OPTIONS='"configOptions":[{"id":"model","category":"model","type":"select","options":[{"value":"m1","name":"One"},{"value":"m1-pro","name":"Pro"}]},{"id":"thought_level","category":"thought_level","type":"select","options":[{"value":"low","name":"Low"},{"value":"high","name":"High"}]}]'
MODELS='"models":{"availableModels":[{"modelId":"m1-high"},{"modelId":"m1-low"},{"modelId":"m1-pro-high"}]}'
prompts=0
dialogue() {
  while read -r mark said <&3; do
    if [ "$mark" = '~' ]; then
      # Takes its time to read an answer, and notes a message that did not wait for it.
      sleep 0.5
      perl -e 'vec($r, 0, 1) = 1; exit !select($r, undef, undef, 0)' && echo EARLY >> received.jsonl
    elif [ "$mark" = '>' ]; then
      receive
      case "$line" in *'"method":"session/prompt"'*)
        prompts=$((prompts + 1)); eval "prompt$prompts=$id" ;;
      esac
    else
      printf '%s\n' "$said" | sed -e "s/\"PROMPT1\"/$prompt1/" -e "s/\"PROMPT2\"/$prompt2/" -e "s|\$DIR|$PWD|g"
    fi
  done 3< dialogue.txt
}
while :; do
  if [ -n "$ready" ]; then dialogue; ready=; fi
  receive
  case "$line" in
    *'"method":"initialize"'*) answer '{"protocolVersion":1}' ;;
    *'"method":"session/new"'*|*'"method":"session/resume"'*)
      if [ -e signed-out ]; then fail -32000 'Authentication required'; continue; fi
      answer "{\"sessionId\":\"the-session\",$MODELS,$OPTIONS}"
      echo '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"the-session","update":{"sessionUpdate":"available_commands_update","availableCommands":[{"name":"compact","description":"Compacts"},{"name":"plan","description":"Plans"},{"name":"goal","description":"Runs","input":{"hint":"what"}}]}}}' ;;
    *'"method":"session/set_config_option"'*) answer "{$OPTIONS}" ;;
    *'"method":"session/set_mode"'*)
      if [ -e no-mode ]; then fail -32602 'Unknown mode'; else answer '{}'; ready=1; fi ;;
  esac
done
"##;

struct FakeCli {
    dir: PathBuf,
}

impl FakeCli {
    /// Repeats the recording `dialogue`, if there is one with that name.
    fn new(name: &str, dialogue: &str) -> Self {
        let cli = Self::running(name, SERVER);
        let recorded = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(format!("{dialogue}.txt"));
        let recorded = fs::read_to_string(recorded).unwrap_or_else(|_| dialogue.to_owned());
        fs::write(cli.dir.join("dialogue.txt"), recorded).expect("dialogue");
        cli
    }

    fn running(name: &str, script: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("kira-antigravity-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        let program = dir.join("agy");
        fs::write(&program, script).expect("script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
        Self { dir }
    }

    fn driver(&self) -> AntigravityDriver {
        AntigravityDriver::with_program(self.dir.join("agy"))
    }

    fn config(&self, permission_mode: PermissionMode) -> SessionConfig {
        SessionConfig {
            working_dir: self.dir.clone(),
            model: ModelId::new("m1"),
            permission_mode,
            effort: Some(Effort::Low),
            spent_usd: 0.0,
            tools: None,
        }
    }

    async fn start(&self, mode: PermissionMode) -> AgentSession {
        let started = self.driver().start(self.config(mode)).await;
        started.expect("starts")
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

async fn next(session: &mut AgentSession) -> AgentEvent {
    tokio::time::timeout(Duration::from_secs(10), session.events.recv())
        .await
        .expect("in time")
        .expect("an event")
}

/// Everything until the turn ends, answering every permission with `decision`.
async fn finish(session: &mut AgentSession, decision: PermissionDecision) -> Vec<AgentEvent> {
    let mut events = Vec::new();
    loop {
        let event = next(session).await;
        if let AgentEvent::PermissionRequested { request } = &event {
            let answered = session.handle.respond(&request.id, decision).await;
            answered.expect("answers");
        }
        let ended = matches!(event, AgentEvent::TurnCompleted | AgentEvent::Failed { .. });
        events.push(event);
        if ended {
            return events;
        }
    }
}

async fn replay(name: &str, mode: PermissionMode, yes: bool) -> (FakeCli, Vec<AgentEvent>) {
    let cli = FakeCli::new(name, name);
    let mut session = cli.start(mode).await;
    let mut prompt = Prompt::from("go");
    prompt.id = Some(7);
    session.handle.send(&prompt).await.expect("sends");
    let decision = if yes {
        PermissionDecision::Allow
    } else {
        PermissionDecision::Deny
    };
    let events = finish(&mut session, decision).await;
    session.handle.stop().await.expect("stops");
    (cli, events)
}

fn asked(events: &[AgentEvent]) -> Vec<&PermissionRequest> {
    let requests = events.iter().filter_map(|event| match event {
        AgentEvent::PermissionRequested { request } => Some(request),
        _ => None,
    });
    requests.collect()
}

fn messages(events: &[AgentEvent]) -> Vec<&str> {
    let texts = events.iter().filter_map(|event| match event {
        AgentEvent::Message { message } => Some(message.text.as_str()),
        _ => None,
    });
    texts.collect()
}

/// The tools used and whether each one worked.
fn tools(events: &[AgentEvent]) -> Vec<(&str, &str, bool)> {
    let started = events.iter().filter_map(|event| match event {
        AgentEvent::ToolStarted {
            id, name, summary, ..
        } => {
            let worked = events.iter().find_map(|event| match event {
                AgentEvent::ToolFinished { id: ended, success } if ended == id => Some(*success),
                _ => None,
            });
            Some((name.as_str(), summary.as_str(), worked.expect("finishes")))
        }
        _ => None,
    });
    started.collect()
}

fn usage(events: &[AgentEvent]) -> Vec<Usage> {
    let used = events.iter().filter_map(|event| match event {
        AgentEvent::Usage {
            usage,
            context_window,
        } => {
            assert_eq!(*context_window, Some(1_048_576));
            Some(*usage)
        }
        _ => None,
    });
    used.collect()
}

#[tokio::test]
async fn asks_before_it_edits_and_runs_commands() {
    let (cli, events) = replay("edit", PermissionMode::Ask, true).await;

    let resume_token = Some(ResumeToken::new("the-session"));
    let started = events
        .iter()
        .position(|event| {
            *event
                == AgentEvent::Started {
                    resume_token: resume_token.clone(),
                }
        })
        .expect("can be resumed");
    let read = AgentEvent::PromptsRead { ids: vec![7] };
    assert_eq!(events[started + 1], read);
    assert_eq!(
        tools(&events),
        [
            ("Edit", "hello.txt", true),
            ("Shell", "printf done > out.txt", true)
        ]
    );
    let requests = asked(&events);
    assert_eq!(requests.len(), 2);
    assert_eq!(
        (requests[0].tool.as_str(), requests[0].summary.as_str()),
        ("Edit", "hello.txt")
    );
    assert!(requests[0].detail.contains("+hi"), "{}", requests[0].detail);
    assert!(requests[1].detail.contains("printf done > out.txt"));
    assert_eq!(messages(&events), ["OK"]);
    assert_eq!(
        usage(&events),
        [Usage {
            input_tokens: 14_952,
            output_tokens: 209,
            cached_input_tokens: 10_261,
            cost_usd: None,
        }]
    );
    assert!(events.contains(&AgentEvent::ContextSize { tokens: 12_743 }));
    assert_eq!(cli.received().matches(r#""optionId":"allow""#).count(), 2);
}

#[tokio::test]
async fn refuses_what_the_user_denies() {
    let (cli, events) = replay("deny", PermissionMode::Ask, false).await;
    assert_eq!(tools(&events), [("Edit", "hello.txt", false)]);
    assert!(cli.received().contains(r#""optionId":"deny""#));

    let (cli, events) = replay("protected", PermissionMode::AcceptEdits, false).await;
    assert!(cli.received().contains(r#""modeId":"accept-edits""#));
    assert_eq!(asked(&events)[0].summary, ".git/hooks/demo.txt");
}

#[tokio::test]
async fn planning_shows_the_plan_and_changes_nothing() {
    let (cli, events) = replay("plan", PermissionMode::Plan, true).await;
    assert!(cli.received().contains(r#""modeId":"plan""#));
    let said = messages(&events);
    assert!(said[0].starts_with("## Goal Description"), "{said:?}");
    assert!(said[1].starts_with("I have created"), "{said:?}");

    // The same requests as when it asks, refused without asking the user.
    let cli = FakeCli::new("plan-refuses", "edit");
    let mut session = cli.start(PermissionMode::Plan).await;
    session.handle.send(&"go".into()).await.expect("sends");
    let events = finish(&mut session, PermissionDecision::Allow).await;
    assert!(asked(&events).is_empty());
    let received = cli.received();
    assert_eq!(received.matches(r#""optionId":"deny""#).count(), 2);
    assert!(!received.contains(r#""optionId":"allow""#));
}

#[tokio::test]
async fn shows_subagents_until_the_turn_ends() {
    let (_cli, events) = replay("subagents", PermissionMode::Ask, true).await;
    let names: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::SubagentStarted { subagent } => Some(subagent.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["One Txt Writer", "Two Txt Runner"]);
    let ended = events
        .iter()
        .filter(|event| matches!(event, AgentEvent::SubagentFinished { .. }));
    assert_eq!(ended.count(), 2);
    // What they do is not part of the conversation, but what they ask is.
    assert!(tools(&events).is_empty());
    let requests = asked(&events);
    assert_eq!(requests.len(), 2);
    assert!(requests.iter().all(|request| request.subagent.is_some()));
    assert_eq!(messages(&events).len(), 3);
    assert_eq!(events.last(), Some(&AgentEvent::TurnCompleted));
}

#[tokio::test]
async fn a_message_sent_during_a_turn_joins_it() {
    let cli = FakeCli::new("steer", "steer");
    let mut session = cli.start(PermissionMode::Ask).await;
    let numbered = |id, text: &str| {
        let mut prompt = Prompt::from(text);
        prompt.id = Some(id);
        prompt
    };
    session.handle.send(&numbered(1, "a")).await.expect("sends");
    let mut events = Vec::new();
    loop {
        let event = next(&mut session).await;
        if let AgentEvent::PermissionRequested { request } = &event {
            let allow = PermissionDecision::Allow;
            let answered = session.handle.respond(&request.id, allow).await;
            answered.expect("answers");
            session.handle.send(&numbered(2, "b")).await.expect("sends");
            break;
        }
        events.push(event);
    }
    events.extend(finish(&mut session, PermissionDecision::Allow).await);

    let read: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::PromptsRead { ids } => Some(ids.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(read, [[1], [2]]);
    assert_eq!(tools(&events), [("Shell", "sleep 8", true)]);
    assert_eq!(messages(&events), ["ONE TWO"]);
    assert_eq!(usage(&events).len(), 2);
    let ends = events
        .iter()
        .filter(|event| matches!(event, AgentEvent::TurnCompleted));
    assert_eq!(ends.count(), 1);
}

#[tokio::test]
async fn names_the_tools_of_kira_as_the_other_drivers() {
    let (_cli, events) = replay("mcp", PermissionMode::Ask, true).await;
    let requests = asked(&events);
    assert_eq!(requests[0].tool, "mcp__kira__run_task");
    let kind = ToolKind::Mcp {
        server: "kira".to_owned(),
        tool: "run_task".to_owned(),
        plugin: None,
    };
    assert!(events.iter().any(|event| matches!(
        event,
        AgentEvent::ToolStarted { kind: used, summary, .. }
            if *used == kind && summary == r#"{"task":"hi"}"#
    )));
}

#[tokio::test]
async fn keeps_a_message_until_the_permission_is_answered() {
    let dialogue = r#">
< {"jsonrpc":"2.0","id":100,"method":"session/request_permission","params":{"sessionId":"the-session","toolCall":{"toolCallId":"c1","title":"printf hi","kind":"execute"},"options":[{"optionId":"yes","name":"Allow","kind":"allow_once"},{"optionId":"no","name":"Deny","kind":"reject_once"}]}}
>
~
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"the-session","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"ran"}}}}
>
< {"jsonrpc":"2.0","id":"PROMPT1","result":{"stopReason":"end_turn"}}
< {"jsonrpc":"2.0","id":"PROMPT2","result":{"stopReason":"end_turn"}}
"#;
    let cli = FakeCli::new("held", dialogue);
    let mut session = cli.start(PermissionMode::Ask).await;
    session.handle.send(&"first".into()).await.expect("sends");
    let request = loop {
        if let AgentEvent::PermissionRequested { request } = next(&mut session).await {
            break request;
        }
    };
    session.handle.send(&"second".into()).await.expect("sends");
    let answered = session
        .handle
        .respond(&request.id, PermissionDecision::Allow)
        .await;
    answered.expect("answers");
    finish(&mut session, PermissionDecision::Allow).await;
    session.handle.stop().await.expect("stops");

    let received = cli.received();
    let answer = received.find(r#""optionId":"yes""#).expect("answered");
    let second = received.find(r#""text":"second""#).expect("sent");
    assert!(answer < second, "{received}");
    assert!(!received.contains("EARLY"), "{received}");
}

#[tokio::test]
async fn asks_the_user_and_sends_the_answer() {
    let cli = FakeCli::new("question", "question");
    let mut session = cli.start(PermissionMode::Ask).await;
    session.handle.send(&"go".into()).await.expect("sends");
    let request = loop {
        if let AgentEvent::QuestionsAsked { request } = next(&mut session).await {
            break request;
        }
    };
    assert!(request.blocking);
    assert_eq!(request.questions[0].text, "Which color do you prefer?");
    let reply = QuestionReply::Answered {
        answers: vec![vec!["Blue".to_owned()]],
    };
    let answered = session.handle.answer(&request.id, &reply).await;
    answered.expect("answers");
    assert!(matches!(
        session.handle.answer(&request.id, &reply).await,
        Err(Error::UnknownQuestionRequest)
    ));
    let events = finish(&mut session, PermissionDecision::Deny).await;
    assert!(tools(&events).is_empty());
    let received = cli.received();
    assert!(received.contains(r#""content":{"q1":"2"}"#), "{received}");
}

#[tokio::test]
async fn opens_the_session_as_the_user_chose() {
    let cli = FakeCli::new("open", "edit");
    let mut config = cli.config(PermissionMode::Ask);
    config.tools = Some(ToolServer {
        url: "http://127.0.0.1:9/mcp".to_owned(),
        token: "s3cret".to_owned(),
    });
    let token = ResumeToken::new("the-session");
    let session = cli.driver().resume(token, config).await.expect("resumes");
    let image = Image::new(b"GIF89a".to_vec()).expect("image");
    let prompt = Prompt::with_images("look", vec![image]).expect("prompt");
    session.handle.send(&prompt).await.expect("sends");
    session.handle.stop().await.expect("stops");

    let received = cli.received();
    for sent in [
        r#""method":"session/resume""#,
        r#""sessionId":"the-session""#,
        r#""value":"Bearer s3cret""#,
        r#""configId":"model""#,
        r#""value":"m1""#,
        r#""configId":"thought_level""#,
        r#""value":"low""#,
        r#""modeId":"default""#,
        r#""mimeType":"image/gif""#,
    ] {
        assert!(received.contains(sent), "{sent} not in {received}");
    }
    let read = |file: &str| fs::read_to_string(cli.dir.join(file)).expect("file");
    assert_eq!(read("arguments").trim(), "acp");
    assert!(!read("environment").contains("s3cret"));
}

#[tokio::test]
async fn says_why_a_session_cannot_start() {
    let cli = FakeCli::new("refused", "");
    let mut config = cli.config(PermissionMode::Ask);
    config.model = ModelId::new("other");
    assert!(matches!(
        cli.driver().start(config).await,
        Err(Error::UnknownModel(_))
    ));
    let mut config = cli.config(PermissionMode::Ask);
    config.effort = Some(Effort::Max);
    assert!(matches!(
        cli.driver().start(config).await,
        Err(Error::UnsupportedEffort)
    ));

    fs::write(cli.dir.join("no-mode"), "").expect("file");
    assert!(matches!(
        cli.driver().start(cli.config(PermissionMode::Ask)).await,
        Err(Error::UnsupportedPermissionMode(PermissionMode::Ask))
    ));
    fs::write(cli.dir.join("signed-out"), "").expect("file");
    assert!(matches!(
        cli.driver().start(cli.config(PermissionMode::Ask)).await,
        Err(Error::NotAuthenticated { .. })
    ));
    assert_dies(cli.grandchild()).await;

    let old = FakeCli::running("old", "#!/bin/sh\necho 'unknown command' >&2\nexit 2\n");
    assert!(matches!(
        old.driver().start(old.config(PermissionMode::Ask)).await,
        Err(Error::Protocol(message)) if message.contains("unknown command")
    ));
    let missing = AntigravityDriver::with_program("/nowhere/agy");
    assert!(matches!(
        missing.start(old.config(PermissionMode::Ask)).await,
        Err(Error::NotInstalled { program }) if program == "agy"
    ));
}

#[tokio::test]
async fn keeps_the_mode_the_user_chose() {
    let dialogue = concat!(
        "> prompt\n",
        r#"< {"method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"a"}}}}"#,
        "\n",
        r#"< {"method":"session/update","params":{"update":{"sessionUpdate":"current_mode_update","currentModeId":"auto"}}}"#,
        "\n> set_mode\n",
        r#"< {"id":"PROMPT1","result":{"stopReason":"end_turn"}}"#,
        "\n",
    );
    let cli = FakeCli::new("mode", dialogue);
    let mut session = cli.start(PermissionMode::Ask).await;
    session.handle.send(&"go".into()).await.expect("sends");
    finish(&mut session, PermissionDecision::Deny).await;
    let received = cli.received();
    let last = received.lines().last().expect("lines");
    assert!(
        last.contains(r#""method":"session/set_mode""#) && last.contains(r#""modeId":"default""#),
        "{last}"
    );
}

#[tokio::test]
async fn a_failed_turn_leaves_nothing_open() {
    let dialogue = concat!(
        "> prompt\n",
        r#"< {"method":"session/update","params":{"update":{"sessionUpdate":"tool_call","toolCallId":"c","name":"run_command","status":"pending","rawInput":{"CommandLine":"ls"}}}}"#,
        "\n",
        r#"< {"id":"9","method":"session/request_permission","params":{"toolCall":{"toolCallId":"c","name":"run_command"},"options":[{"optionId":"no","kind":"reject_once"}]}}"#,
        "\n",
        r#"< {"id":"PROMPT1","error":{"code":-32603,"message":"quota exhausted"}}"#,
        "\n> answer\n",
    );
    let cli = FakeCli::new("failed", dialogue);
    let mut session = cli.start(PermissionMode::Ask).await;
    session.handle.send(&"go".into()).await.expect("sends");
    let mut events = Vec::new();
    while !matches!(events.last(), Some(AgentEvent::Failed { .. })) {
        events.push(next(&mut session).await);
    }
    assert_eq!(tools(&events), [("Shell", "ls", false)]);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::PermissionCancelled { .. }))
    );
    assert!(matches!(
        events.last(),
        Some(AgentEvent::Failed { message }) if message.contains("quota exhausted")
    ));
}

#[tokio::test]
async fn stopping_or_dropping_ends_the_whole_process_tree() {
    let cli = FakeCli::new("stop", "edit");
    let mut session = cli.start(PermissionMode::Ask).await;
    session.handle.stop().await.expect("stops");
    session.handle.stop().await.expect("stopping twice is fine");
    assert_dies(cli.grandchild()).await;
    assert_eq!(session.events.recv().await, None);
    assert!(matches!(
        session.handle.send(&"late".into()).await,
        Err(Error::SessionClosed)
    ));

    let session = cli.start(PermissionMode::Ask).await;
    let grandchild = cli.grandchild();
    drop(session.handle);
    assert_dies(grandchild).await;
}

#[tokio::test]
async fn lists_what_the_cli_offers() {
    let cli = FakeCli::new("offers", "");
    let models = cli.driver().models().await.expect("models");
    let models: Vec<_> = models
        .iter()
        .map(|model| (model.name.as_str(), model.efforts.as_slice()))
        .collect();
    assert_eq!(
        models,
        [
            ("One", [Effort::Low, Effort::High].as_slice()),
            ("Pro", [Effort::High].as_slice()),
        ]
    );
    assert_dies(cli.grandchild()).await;

    let commands = cli.driver().commands(&cli.dir).await.expect("commands");
    let commands: Vec<_> = commands
        .iter()
        .map(|command| (command.name.as_str(), command.argument_hint.as_str()))
        .collect();
    assert_eq!(commands, [("compact", ""), ("goal", "what")]);

    let usage = r#"{"command":{"data":{"groups":[{"buckets":[{"window":"weekly","remaining_fraction":0.75}]}]}}}"#;
    fs::write(cli.dir.join("usage.json"), usage).expect("file");
    assert_eq!(
        cli.driver().limits().await.expect("limits"),
        [UsageLimit {
            window_minutes: 10_080,
            used_percent: 25.0,
            resets_at: None,
        }]
    );
}
