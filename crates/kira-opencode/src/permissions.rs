//! What the agent may do without asking.
//!
//! The CLI allows almost everything by default, and a project can allow the rest. It also takes
//! configuration from the environment, which wins over any file, so each session gets rules of
//! its own without touching the user's files. They are the rules the CLI had already resolved,
//! where whatever changes something without asking now asks: what the user forbids stays
//! forbidden.

use std::{io, path::Path, process::Stdio, time::Duration};

use kira_core::{Error, PermissionMode, Result, agent_command};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::time::timeout;

use crate::PROGRAM;

/// The variable the CLI reads configuration from.
pub(crate) const CONFIG: &str = "OPENCODE_CONFIG_CONTENT";
/// The agents a session of Kira works with. The others the user could choose are not used.
pub(crate) const BUILD: &str = "build";
pub(crate) const PLAN: &str = "plan";

const TIMEOUT: Duration = Duration::from_secs(30);

const ANY: &str = "*";
const EDIT: &str = "edit";
const SUBAGENT: &str = "subagent";
/// What only reads, or asks the user by itself.
const HARMLESS: [&str; 5] = ["read", "glob", "grep", "skill", "question"];
/// What may not be used while planning, whatever the user allows.
const CHANGES: [&str; 3] = [EDIT, "shell", "generate_image"];
/// Files that run code or decide what the agent may do. Editing them asks even when edits are
/// accepted.
const PROTECTED: [&str; 8] = [
    ".git",
    ".git/*",
    "*/.git",
    "*/.git/*",
    ".opencode/*",
    "*/.opencode/*",
    "opencode.json*",
    "*/opencode.json*",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Effect {
    Allow,
    Ask,
    Deny,
}

/// The last rule that matches decides.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Rule {
    action: String,
    resource: String,
    effect: Effect,
}

impl Rule {
    fn new(action: &str, resource: &str, effect: Effect) -> Self {
        Self {
            action: action.to_owned(),
            resource: resource.to_owned(),
            effect,
        }
    }
}

/// An agent of the CLI, its own or one the user or the project defines.
#[derive(Debug, Deserialize)]
pub(crate) struct Agent {
    id: String,
    mode: String,
    permissions: Vec<Rule>,
}

impl Agent {
    fn is_subagent(&self) -> bool {
        self.mode != "primary"
    }
}

/// The agents there are in a folder. The CLI runs on its own for it: otherwise it would leave a
/// service in the background.
pub(crate) async fn agents(program: &Path, dir: &Path) -> Result<Vec<Agent>> {
    let mut command = agent_command(program, dir).await;
    command
        .args(["debug", "agents", "--standalone"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let output = timeout(TIMEOUT, command.output())
        .await
        .map_err(|_| Error::Timeout)?
        // A missing folder produces the same error, which opening the session explains.
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound if dir.is_dir() => Error::NotInstalled {
                program: PROGRAM.to_owned(),
            },
            _ => Error::Io(error),
        })?;
    // Without them Kira cannot tell what the agent may do. What it said instead may describe the
    // user's configuration.
    serde_json::from_slice(&output.stdout).map_err(|_| {
        Error::Protocol("OpenCode did not say its agents; it may need an update".to_owned())
    })
}

/// The configuration that makes every agent ask as `mode` says.
pub(crate) fn config(agents: &[Agent], mode: PermissionMode) -> String {
    let subagents: Vec<_> = agents
        .iter()
        .filter(|agent| agent.is_subagent())
        .map(|agent| agent.id.as_str())
        .collect();
    let used = agents
        .iter()
        .filter(|agent| agent.is_subagent() || [BUILD, PLAN].contains(&agent.id.as_str()));
    let guarded: Map<String, Value> = used
        .map(|agent| {
            let mut rules = Vec::new();
            for rule in &agent.permissions {
                guard(rule, mode, &subagents, &mut rules);
            }
            if mode == PermissionMode::Plan {
                rules.extend(CHANGES.map(|action| Rule::new(action, ANY, Effect::Deny)));
            }
            (agent.id.clone(), json!({ "permissions": rules }))
        })
        .collect();
    json!({ "agents": guarded }).to_string()
}

/// Adds a rule that allows no more than the user chose in Kira.
fn guard(rule: &Rule, mode: PermissionMode, subagents: &[&str], rules: &mut Vec<Rule>) {
    let Rule {
        action,
        resource,
        effect,
    } = rule;
    if *effect != Effect::Allow {
        rules.push(rule.clone());
        return;
    }
    let edits = |rules: &mut Vec<Rule>| {
        rules.push(Rule::new(EDIT, resource, Effect::Allow));
        rules.extend(PROTECTED.map(|path| Rule::new(EDIT, path, Effect::Ask)));
    };
    // One that appears during the session has no rules, so it could do anything.
    let starts = |rules: &mut Vec<Rule>| {
        rules.push(Rule::new(SUBAGENT, ANY, Effect::Deny));
        let known = subagents.iter();
        rules.extend(known.map(|id| Rule::new(SUBAGENT, id, Effect::Allow)));
    };
    let accepts = mode == PermissionMode::AcceptEdits;
    match action.as_str() {
        ANY => {
            rules.push(Rule::new(ANY, resource, Effect::Ask));
            rules.extend(HARMLESS.map(|action| Rule::new(action, resource, Effect::Allow)));
            if accepts {
                edits(rules);
            }
            if resource == ANY {
                starts(rules);
            }
        }
        EDIT if accepts => edits(rules),
        SUBAGENT if resource == ANY => starts(rules),
        SUBAGENT if subagents.contains(&resource.as_str()) => rules.push(rule.clone()),
        action if HARMLESS.contains(&action) => rules.push(rule.clone()),
        action => rules.push(Rule::new(action, resource, Effect::Ask)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the CLI matches: `*` is any text.
    fn matches(pattern: &str, text: &str) -> bool {
        match pattern.split_once('*') {
            None => pattern == text,
            Some((start, rest)) => text.strip_prefix(start).is_some_and(|text| {
                (0..=text.len())
                    .filter_map(|from| text.get(from..))
                    .any(|text| matches(rest, text))
            }),
        }
    }

    fn effect(config: &str, agent: &str, action: &str, resource: &str) -> Effect {
        let config: Value = serde_json::from_str(config).expect("json");
        let rules = config["agents"][agent]["permissions"].clone();
        let rules: Vec<Rule> = serde_json::from_value(rules).expect("rules");
        let last = rules
            .iter()
            .rev()
            .find(|rule| matches(&rule.action, action) && matches(&rule.resource, resource));
        last.expect("a rule").effect
    }

    /// A project that allows everything, and a user who forbids one thing.
    fn resolved() -> Vec<Agent> {
        let agents = json!([
            { "id": "build", "name": "Build", "mode": "primary", "permissions": [
                { "action": "*", "resource": "*", "effect": "allow" },
                { "action": "read", "resource": "*.env", "effect": "ask" },
                { "action": "shell", "resource": "rm *", "effect": "deny" },
            ] },
            { "id": "plan", "mode": "primary", "permissions": [
                { "action": "*", "resource": "*", "effect": "allow" },
            ] },
            { "id": "title", "mode": "primary", "permissions": [] },
            { "id": "explore", "mode": "subagent", "permissions": [
                { "action": "*", "resource": "*", "effect": "deny" },
                { "action": "grep", "resource": "*", "effect": "allow" },
                { "action": "shell", "resource": "*", "effect": "allow" },
            ] },
            { "id": "free", "mode": "all", "permissions": [
                { "action": "*", "resource": "*", "effect": "allow" },
                { "action": "edit", "resource": "src/*", "effect": "allow" },
            ] },
        ]);
        serde_json::from_value(agents).expect("agents")
    }

    #[test]
    fn whatever_changes_something_asks() {
        let config = config(&resolved(), PermissionMode::Ask);
        for agent in ["build", "plan", "free"] {
            for action in ["edit", "shell", "execute", "webfetch", "github_delete"] {
                assert_eq!(effect(&config, agent, action, "src/a"), Effect::Ask);
            }
            let outside = effect(&config, agent, "external_directory", "/etc/*");
            assert_eq!(outside, Effect::Ask);
            assert_eq!(effect(&config, agent, "read", "a.rs"), Effect::Allow);
        }
        assert!(!config.contains("title"));
    }

    #[test]
    fn what_the_user_restricts_stays_restricted() {
        for mode in [PermissionMode::Ask, PermissionMode::AcceptEdits] {
            let config = config(&resolved(), mode);
            assert_eq!(effect(&config, "build", "shell", "rm -r a"), Effect::Deny);
            assert_eq!(effect(&config, "build", "read", "a/.env"), Effect::Ask);
            assert_eq!(effect(&config, "explore", "edit", "a"), Effect::Deny);
            assert_eq!(effect(&config, "explore", "shell", "ls"), Effect::Ask);
            assert_eq!(effect(&config, "explore", "grep", "a"), Effect::Allow);
        }
    }

    #[test]
    fn accepting_edits_protects_what_runs_code() {
        let config = config(&resolved(), PermissionMode::AcceptEdits);
        for agent in ["build", "free"] {
            assert_eq!(effect(&config, agent, "edit", "src/a.rs"), Effect::Allow);
            for path in [".git/hooks/a", "/p/.git/config", "/p/opencode.jsonc"] {
                assert_eq!(effect(&config, agent, "edit", path), Effect::Ask);
            }
            assert_eq!(effect(&config, agent, "shell", "ls"), Effect::Ask);
        }
    }

    #[test]
    fn planning_changes_nothing() {
        let config = config(&resolved(), PermissionMode::Plan);
        for agent in ["build", "plan", "explore", "free"] {
            for action in CHANGES {
                assert_eq!(effect(&config, agent, action, "src/a"), Effect::Deny);
            }
        }
        assert_eq!(effect(&config, "plan", "read", "a"), Effect::Allow);
        assert_eq!(effect(&config, "plan", "kira_start_task", "*"), Effect::Ask);
    }

    #[test]
    fn only_subagents_with_rules_can_start() {
        let config = config(&resolved(), PermissionMode::Ask);
        assert_eq!(effect(&config, "build", "subagent", "free"), Effect::Allow);
        assert_eq!(effect(&config, "build", "subagent", "new"), Effect::Deny);
    }
}
