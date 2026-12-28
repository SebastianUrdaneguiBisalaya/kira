//! The part of MCP the tools need: JSON-RPC messages, each with one JSON answer.

use kira_core::{SessionId, TOOL_SERVER};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{CallError, Tool, Tools};

/// Versions of the protocol whose tools work as here, latest first.
const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const METHOD_NOT_FOUND: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;

#[derive(Deserialize)]
struct Request {
    /// Notifications have none.
    id: Option<Value>,
    /// Answers have none.
    method: Option<String>,
    #[serde(default)]
    params: Value,
}

#[derive(Deserialize)]
struct Call {
    name: String,
    #[serde(default)]
    arguments: Value,
}

/// What to answer to a message.
#[derive(Debug, PartialEq)]
pub(crate) enum Reply {
    /// The answer to a request.
    Answer(Value),
    /// It was received and needs no answer.
    Accepted,
    /// It is no message of the protocol.
    Invalid(Value),
}

/// Handles one message of a session.
pub(crate) async fn handle(tools: &dyn Tools, session: &SessionId, body: &[u8]) -> Reply {
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return Reply::Invalid(failure(&Value::Null, PARSE_ERROR, "invalid JSON"));
    };
    // Also refuses several messages in one, which the protocol dropped.
    let Some(Ok(request)) = message.is_object().then(|| Request::deserialize(message)) else {
        return Reply::Invalid(failure(&Value::Null, INVALID_REQUEST, "invalid request"));
    };
    let (Some(id), Some(method)) = (request.id, request.method) else {
        return Reply::Accepted;
    };
    let answered = match method.as_str() {
        "initialize" => Ok(greeting(&request.params)),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let listed: Vec<_> = tools.list(session).await.iter().map(describe).collect();
            Ok(json!({ "tools": listed }))
        }
        "tools/call" => call(tools, session, request.params).await,
        _ => Err((METHOD_NOT_FOUND, "method not found")),
    };
    Reply::Answer(match answered {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => failure(&id, code, message),
    })
}

fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// Agrees on the version the agent asks for, or offers the latest one.
fn greeting(params: &Value) -> Value {
    let asked = params["protocolVersion"].as_str().unwrap_or_default();
    let version = VERSIONS.iter().find(|version| **version == asked);
    json!({
        "protocolVersion": version.unwrap_or(&VERSIONS[0]),
        "capabilities": { "tools": {} },
        "serverInfo": { "name": TOOL_SERVER, "version": env!("CARGO_PKG_VERSION") },
    })
}

fn describe(tool: &Tool) -> Value {
    json!({
        "name": tool.name,
        "description": tool.description,
        "inputSchema": tool.input,
        "annotations": {
            "readOnlyHint": tool.read_only,
            "destructiveHint": false,
            // What needs approval reaches outside: it uses accounts of the user. Some agents run
            // without asking a tool that is neither this nor destructive.
            "openWorldHint": !tool.read_only,
        },
    })
}

async fn call(
    tools: &dyn Tools,
    session: &SessionId,
    params: Value,
) -> Result<Value, (i32, &'static str)> {
    let Ok(Call { name, arguments }) = Call::deserialize(params) else {
        return Err((INVALID_PARAMS, "invalid call"));
    };
    let (text, failed) = match tools.call(session, &name, arguments).await {
        Ok(result) => (result.to_string(), false),
        Err(CallError::UnknownTool) => return Err((INVALID_PARAMS, "unknown tool")),
        // Part of the result, and not a protocol error, so that the agent reads it.
        Err(CallError::Failed(reason)) => (reason, true),
    };
    Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
}
