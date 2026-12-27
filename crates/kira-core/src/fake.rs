//! A scripted driver for tests, so no test needs a real provider or account.
//!
//! It echoes each message back as the agent's reply.

use std::sync::{Mutex, PoisonError};

use tokio::sync::mpsc;

use crate::{
    AgentDriver, AgentEvent, AgentSession, Capabilities, DriverFuture, EVENT_BUFFER, Error,
    Message, Model, ModelId, PermissionDecision, PermissionId, PermissionMode, Prompt, ProviderId,
    ResumeToken, Role, SessionConfig, SessionHandle,
};

/// The only model of the fake provider.
pub const FAKE_MODEL: &str = "fake-model";

/// A driver that needs no external process.
#[derive(Debug, Default)]
pub struct FakeDriver;

impl FakeDriver {
    fn open(&self, token: ResumeToken, config: &SessionConfig) -> crate::Result<AgentSession> {
        if config.model.as_str() != FAKE_MODEL {
            return Err(Error::UnknownModel(config.model.clone()));
        }
        if !self
            .capabilities()
            .permission_modes
            .contains(&config.permission_mode)
        {
            return Err(Error::UnsupportedPermissionMode(config.permission_mode));
        }
        let (sender, events) = mpsc::channel(EVENT_BUFFER);
        sender
            .try_send(AgentEvent::Started {
                resume_token: Some(token),
            })
            .map_err(|_| Error::SessionClosed)?;
        Ok(AgentSession {
            handle: Box::new(FakeHandle {
                sender: Mutex::new(Some(sender)),
            }),
            events,
        })
    }
}

impl AgentDriver for FakeDriver {
    fn id(&self) -> ProviderId {
        ProviderId::new("fake")
    }

    fn name(&self) -> String {
        "Fake".to_owned()
    }

    fn is_installed(&self) -> bool {
        true
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resume: true,
            permission_modes: vec![PermissionMode::Ask, PermissionMode::Plan],
            ..Capabilities::default()
        }
    }

    fn models(&self) -> DriverFuture<'_, Vec<Model>> {
        Box::pin(async {
            Ok(vec![Model {
                id: ModelId::new(FAKE_MODEL),
                name: "Fake".to_owned(),
                efforts: Vec::new(),
            }])
        })
    }

    fn start(&self, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(async move { self.open(ResumeToken::new("fake-conversation"), &config) })
    }

    fn resume(&self, token: ResumeToken, config: SessionConfig) -> DriverFuture<'_, AgentSession> {
        Box::pin(async move { self.open(token, &config) })
    }
}

/// `None` once stopped, which drops the sender and closes the event stream.
struct FakeHandle {
    sender: Mutex<Option<mpsc::Sender<AgentEvent>>>,
}

impl FakeHandle {
    fn sender(&self) -> Option<mpsc::Sender<AgentEvent>> {
        self.sender
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl SessionHandle for FakeHandle {
    fn send<'a>(&'a self, prompt: &'a Prompt) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let sender = self.sender().ok_or(Error::SessionClosed)?;
            let reply = AgentEvent::Message {
                message: Message {
                    role: Role::Assistant,
                    text: prompt.text.clone(),
                },
            };
            for event in [reply, AgentEvent::TurnCompleted] {
                sender.send(event).await.map_err(|_| Error::SessionClosed)?;
            }
            Ok(())
        })
    }

    fn respond<'a>(&'a self, _: &'a PermissionId, _: PermissionDecision) -> DriverFuture<'a, ()> {
        // The fake agent never asks.
        Box::pin(async { Err(Error::UnknownPermissionRequest) })
    }

    fn stop(&self) -> DriverFuture<'_, ()> {
        Box::pin(async {
            self.sender
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(model: &str, permission_mode: PermissionMode) -> SessionConfig {
        SessionConfig {
            working_dir: ".".into(),
            model: ModelId::new(model),
            permission_mode,
            effort: None,
            spent_usd: 0.0,
            tools: None,
        }
    }

    #[tokio::test]
    async fn runs_a_turn_and_stops_through_the_trait() {
        let driver: Box<dyn AgentDriver> = Box::new(FakeDriver);
        let mut session = driver
            .start(config(FAKE_MODEL, PermissionMode::Ask))
            .await
            .expect("session starts");

        assert!(matches!(
            session.events.recv().await,
            Some(AgentEvent::Started { .. })
        ));
        session
            .handle
            .send(&"hello".into())
            .await
            .expect("message is sent");
        assert!(matches!(
            session.events.recv().await,
            Some(AgentEvent::Message { message }) if message.text == "hello"
        ));
        assert_eq!(session.events.recv().await, Some(AgentEvent::TurnCompleted));

        session.handle.stop().await.expect("session stops");
        session.handle.stop().await.expect("stopping twice is fine");
        assert_eq!(session.events.recv().await, None);
        assert!(matches!(
            session.handle.send(&"late".into()).await,
            Err(Error::SessionClosed)
        ));
    }

    #[tokio::test]
    async fn resumes_with_the_given_token() {
        let token = ResumeToken::new("earlier");
        let mut session = FakeDriver
            .resume(token.clone(), config(FAKE_MODEL, PermissionMode::Ask))
            .await
            .expect("session resumes");

        assert_eq!(
            session.events.recv().await,
            Some(AgentEvent::Started {
                resume_token: Some(token)
            })
        );
    }

    #[tokio::test]
    async fn rejects_unknown_models_and_unsupported_modes() {
        assert!(matches!(
            FakeDriver.start(config("other", PermissionMode::Ask)).await,
            Err(Error::UnknownModel(_))
        ));
        assert!(matches!(
            FakeDriver
                .start(config(FAKE_MODEL, PermissionMode::AcceptEdits))
                .await,
            Err(Error::UnsupportedPermissionMode(_))
        ));
    }
}
