//! The whole driver against the installed CLI. It spends the user's plan, so it only runs on
//! request: `cargo test -p kira-antigravity --test real -- --ignored`
//!
//! Its conversations stay in the history of the CLI.

#![cfg(unix)]

use std::{fs, path::PathBuf, process::Command, time::Duration};

use kira_antigravity::AntigravityDriver;
use kira_core::{
    AgentDriver, AgentEvent, AgentSession, Effort, ModelId, PermissionDecision, PermissionMode,
    QuestionReply, ResumeToken, SessionConfig,
};

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("kira-antigravity-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("folder");
        let git = Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&root)
            .status();
        assert!(git.expect("git").success());
        Self(root)
    }

    async fn config(&self, driver: &AntigravityDriver) -> SessionConfig {
        let models = driver.models().await.expect("models");
        // The last one is the cheapest.
        let model = models.last().expect("a model").id.clone();
        SessionConfig {
            working_dir: self.0.clone(),
            model,
            permission_mode: PermissionMode::Ask,
            effort: Some(Effort::Low),
            spent_usd: 0.0,
            tools: None,
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn next(session: &mut AgentSession) -> AgentEvent {
    tokio::time::timeout(Duration::from_secs(90), session.events.recv())
        .await
        .expect("in time")
        .expect("the agent runs")
}

/// The text of the rest of the turn. Allows everything and answers `Blue`.
async fn finish(session: &mut AgentSession) -> String {
    let mut said = String::new();
    loop {
        match next(session).await {
            AgentEvent::PermissionRequested { request } => {
                let allow = PermissionDecision::Allow;
                let answered = session.handle.respond(&request.id, allow).await;
                answered.expect("answers");
            }
            AgentEvent::QuestionsAsked { request } => {
                let answers = vec![vec!["Blue".to_owned()]; request.questions.len()];
                let reply = QuestionReply::Answered { answers };
                let answered = session.handle.answer(&request.id, &reply).await;
                answered.expect("answers");
            }
            AgentEvent::Message { message } => said.push_str(&message.text),
            AgentEvent::Failed { message } => panic!("{message}"),
            AgentEvent::TurnCompleted => return said,
            _ => {}
        }
    }
}

#[tokio::test]
#[ignore = "uses the real CLI"]
async fn lists_models_commands_and_limits() {
    let driver = AntigravityDriver::new();
    let project = Project::new("lists");
    let (models, commands, limits) = tokio::join!(
        driver.models(),
        driver.commands(&project.0),
        driver.limits()
    );
    let models = models.expect("models");
    assert!(
        models.iter().all(|model| !model.efforts.is_empty()),
        "{models:?}"
    );
    assert!(!commands.expect("commands").is_empty());
    assert!(
        limits
            .expect("limits")
            .iter()
            .all(|limit| limit.resets_at.is_some())
    );
}

#[tokio::test]
#[ignore = "uses the real CLI"]
async fn does_not_start_with_an_unknown_model() {
    let driver = AntigravityDriver::new();
    let project = Project::new("unknown");
    let mut config = project.config(&driver).await;
    config.model = ModelId::new("nope");
    assert!(driver.start(config).await.is_err());
}

#[tokio::test]
#[ignore = "uses the real CLI and spends plan usage"]
async fn an_interrupted_session_can_be_continued() {
    let driver = AntigravityDriver::new();
    let project = Project::new("continue");
    let config = project.config(&driver).await;
    let mut session = driver.start(config.clone()).await.expect("starts");
    let ask = "Ask me with your question tool which color I prefer, red or blue. Then write my \
               answer to color.txt with your file tool. Then run `sleep 50`.";
    session.handle.send(&ask.into()).await.expect("sends");
    let mut token: Option<ResumeToken> = None;
    loop {
        match next(&mut session).await {
            AgentEvent::Started { resume_token } => token = resume_token,
            AgentEvent::QuestionsAsked { request } => {
                let answers = vec![vec!["Blue".to_owned()]];
                let reply = QuestionReply::Answered { answers };
                let answered = session.handle.answer(&request.id, &reply).await;
                answered.expect("answers");
            }
            // Interrupted while it waits to run the command.
            AgentEvent::PermissionRequested { request } if request.tool == "Shell" => break,
            AgentEvent::PermissionRequested { request } => {
                let allow = PermissionDecision::Allow;
                let answered = session.handle.respond(&request.id, allow).await;
                answered.expect("answers");
            }
            AgentEvent::Failed { message } => panic!("{message}"),
            AgentEvent::TurnCompleted => panic!("it never ran the command"),
            _ => {}
        }
    }
    session.handle.stop().await.expect("stops");
    let written = fs::read_to_string(project.0.join("color.txt")).expect("file");
    assert!(written.to_lowercase().contains("blue"), "{written}");

    let token = token.expect("can be resumed");
    let mut session = driver.resume(token, config).await.expect("resumes");
    let ask = "Without using tools: which color did I choose? One word.";
    session.handle.send(&ask.into()).await.expect("sends");
    let said = finish(&mut session).await;
    assert!(said.to_lowercase().contains("blue"), "{said}");
    session.handle.stop().await.expect("stops");
}
