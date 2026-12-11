//! Claude Code's names for skills and MCP tools, mapped to [`ToolKind`].
//!
//! - A skill is the `Skill` tool, with the skill in its `skill` argument. A
//!   plugin's skills are named `plugin:skill`; other skill names cannot hold a
//!   colon.
//! - An MCP tool is named `mcp__<server>__<tool>`. A plugin's servers are named
//!   `plugin_<plugin>_<server>`.
//!
//! Anything else, or a name that does not follow these shapes exactly, is
//! built in.

use kira_core::ToolKind;
use serde_json::Value;

/// What the tool `name`, called with `input`, uses.
pub(crate) fn classify(name: &str, input: &Value) -> ToolKind {
    if name == "Skill" {
        return input
            .get("skill")
            .and_then(Value::as_str)
            .and_then(skill)
            .unwrap_or_default();
    }
    name.strip_prefix("mcp__").and_then(mcp).unwrap_or_default()
}

fn skill(name: &str) -> Option<ToolKind> {
    let name = name.trim().trim_start_matches('/');
    let (plugin, name) = match name.split_once(':') {
        Some((plugin, skill)) => (Some(plugin), skill),
        None => (None, name),
    };
    if !is_name(name) || plugin.is_some_and(|plugin| !is_name(plugin)) {
        return None;
    }
    Some(ToolKind::Skill {
        name: name.to_owned(),
        plugin: plugin.map(str::to_owned),
    })
}

fn mcp(rest: &str) -> Option<ToolKind> {
    let (server, tool) = rest.split_once("__")?;
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    // Only when the split is certain: plugin names hold no underscore.
    let plugin = server
        .strip_prefix("plugin_")
        .and_then(|names| names.split_once('_'))
        .filter(|(plugin, server)| is_name(plugin) && !server.is_empty() && !server.contains('_'));
    let (plugin, server) = match plugin {
        Some((plugin, server)) => (Some(plugin.to_owned()), server.to_owned()),
        None => (None, server.to_owned()),
    };
    Some(ToolKind::Mcp {
        server,
        tool: tool.to_owned(),
        plugin,
    })
}

/// Lowercase letters, digits and dashes, as Claude Code requires.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn skill_kind(name: &str, plugin: Option<&str>) -> ToolKind {
        ToolKind::Skill {
            name: name.into(),
            plugin: plugin.map(Into::into),
        }
    }

    fn mcp_kind(server: &str, tool: &str, plugin: Option<&str>) -> ToolKind {
        ToolKind::Mcp {
            server: server.into(),
            tool: tool.into(),
            plugin: plugin.map(Into::into),
        }
    }

    #[test]
    fn recognizes_skills() {
        let call = |skill: Value| classify("Skill", &json!({ "skill": skill }));

        assert_eq!(call(json!("github")), skill_kind("github", None));
        assert_eq!(
            call(json!("commit:commit")),
            skill_kind("commit", Some("commit"))
        );
        assert_eq!(
            call(json!("context-mode:ctx-stats")),
            skill_kind("ctx-stats", Some("context-mode"))
        );
        for unclear in [
            json!(""),
            json!("a:b:c"),
            json!(":x"),
            json!("Bad Name"),
            json!(3),
        ] {
            assert_eq!(call(unclear), ToolKind::Builtin);
        }
        assert_eq!(classify("Skill", &json!({})), ToolKind::Builtin);
    }

    #[test]
    fn recognizes_mcp_tools() {
        let call = |name: &str| classify(name, &json!({}));

        assert_eq!(
            call("mcp__github__create_issue"),
            mcp_kind("github", "create_issue", None)
        );
        assert_eq!(
            call("mcp__plugin_context-mode_context-mode__ctx_search"),
            mcp_kind("context-mode", "ctx_search", Some("context-mode"))
        );
        // The plugin and server cannot be told apart: kept whole.
        assert_eq!(
            call("mcp__plugin_a_b_c__tool"),
            mcp_kind("plugin_a_b_c", "tool", None)
        );
        for unclear in ["mcp__", "mcp__server", "mcp____tool", "mcp__server__"] {
            assert_eq!(call(unclear), ToolKind::Builtin, "{unclear}");
        }
    }

    #[test]
    fn everything_else_is_built_in() {
        for name in ["Read", "Bash", "Task", "skill", "MCP__x__y", ""] {
            assert_eq!(classify(name, &json!({"skill": "x"})), ToolKind::Builtin);
        }
    }
}
