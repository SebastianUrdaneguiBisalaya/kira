//! The server as an agent sees it: over HTTP, with its token.

use std::{sync::Arc, time::Duration};

use kira_core::SessionId;
use kira_mcp::{Access, CallError, Server, Tool, ToolFuture, Tools};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const LIMIT: Duration = Duration::from_secs(5);

/// Says which session calls it.
struct Echo;

impl Tools for Echo {
    fn list<'a>(&'a self, _: &'a SessionId) -> ToolFuture<'a, Vec<Tool>> {
        Box::pin(async {
            vec![Tool {
                name: "who",
                description: "Says who calls.".into(),
                input: json!({ "type": "object" }),
                read_only: true,
            }]
        })
    }

    fn call<'a>(
        &'a self,
        session: &'a SessionId,
        name: &'a str,
        input: Value,
    ) -> ToolFuture<'a, Result<Value, CallError>> {
        Box::pin(async move {
            match name {
                "who" => Ok(json!({ "session": session, "input": input })),
                "hang" => std::future::pending().await,
                "fail" => Err(CallError::Failed("not today".into())),
                _ => Err(CallError::UnknownTool),
            }
        })
    }
}

async fn server() -> Server {
    Server::start(Arc::new(Echo)).await.expect("starts")
}

fn address(access: &Access) -> String {
    let url = &access.server().url;
    let rest = url.strip_prefix("http://").expect("http");
    rest.strip_suffix("/mcp").expect("path").to_owned()
}

/// Sends raw headers and a body. Returns the status and the body of the answer.
async fn exchange(address: &str, head: &str, body: &str) -> (u16, String) {
    let request = format!(
        "{head}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(address).await.expect("connects");
    stream.write_all(request.as_bytes()).await.expect("writes");
    let mut answer = String::new();
    timeout(LIMIT, stream.read_to_string(&mut answer))
        .await
        .expect("answers in time")
        .expect("reads");
    let status = answer.split(' ').nth(1).expect("status");
    let body = answer.split_once("\r\n\r\n").expect("body").1.to_owned();
    (status.parse().expect("number"), body)
}

async fn post(address: &str, token: &str, body: &str) -> (u16, String) {
    let head = format!("POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}");
    exchange(address, &head, body).await
}

async fn ask(access: &Access, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
    let token = &access.server().token;
    let (status, answer) = post(&address(access), token, &body.to_string()).await;
    assert_eq!(status, 200);
    let answer: Value = serde_json::from_str(&answer).expect("JSON");
    assert_eq!(answer["id"], 7);
    answer
}

#[tokio::test]
async fn speaks_the_protocol() {
    let server = server().await;
    let access = server.open(SessionId::new("one")).expect("opens");

    let hello = ask(
        &access,
        "initialize",
        json!({ "protocolVersion": "2025-06-18" }),
    )
    .await;
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(hello["result"]["serverInfo"]["name"], "kira");
    let newer = ask(
        &access,
        "initialize",
        json!({ "protocolVersion": "2099-01-01" }),
    )
    .await;
    assert_eq!(newer["result"]["protocolVersion"], "2025-11-25");

    let list = ask(&access, "tools/list", json!({})).await;
    let tool = &list["result"]["tools"][0];
    assert_eq!(tool["name"], "who");
    assert_eq!(tool["annotations"]["readOnlyHint"], true);

    let failed = ask(&access, "tools/call", json!({ "name": "fail" })).await;
    assert_eq!(failed["result"]["isError"], true);
    assert_eq!(failed["result"]["content"][0]["text"], "not today");
    let unknown = ask(&access, "tools/call", json!({ "name": "other" })).await;
    assert_eq!(unknown["error"]["code"], -32602);
    // What Claude tries first, before going on with `initialize`.
    let method = ask(&access, "server/discover", json!({})).await;
    assert_eq!(method["error"]["code"], -32601);

    let (address, token) = (address(&access), &access.server().token);
    let notification = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert_eq!(post(&address, token, notification).await.0, 202);
    for wrong in ["{", "[]", "3"] {
        assert_eq!(post(&address, token, wrong).await.0, 400, "{wrong}");
    }
}

#[tokio::test]
async fn each_token_is_its_own_session() {
    let server = server().await;
    let one = server.open(SessionId::new("one")).expect("opens");
    let two = server.open(SessionId::new("two")).expect("opens");
    assert_ne!(one.server().token, two.server().token);
    assert_eq!(one.server().token.len(), 64);

    for (access, name) in [(&one, "one"), (&two, "two")] {
        let answer = ask(access, "tools/call", json!({ "name": "who" })).await;
        let text = answer["result"]["content"][0]["text"].as_str();
        let told: Value = serde_json::from_str(text.expect("text")).expect("JSON");
        assert_eq!(told["session"], name);
    }

    // Only the one that closed stops working.
    let (address, token) = (address(&one), one.server().token.clone());
    drop(one);
    assert_eq!(post(&address, &token, "{}").await.0, 401);
    ask(&two, "ping", json!({})).await;
}

#[tokio::test]
async fn refuses_whoever_is_not_an_open_session() {
    let server = server().await;
    let access = server.open(SessionId::new("one")).expect("opens");
    let (address, token) = (address(&access), access.server().token.clone());
    assert!(address.starts_with("127.0.0.1:"));

    for authorization in [
        String::new(),
        "\r\nAuthorization: Bearer ".to_owned(),
        format!("\r\nAuthorization: Bearer {}", "0".repeat(64)),
        format!("\r\nAuthorization: Bearer {}", &token[1..]),
        format!("\r\nAuthorization: Basic {token}"),
        format!("\r\nAuthorization: {token}"),
    ] {
        let head = format!("POST /mcp HTTP/1.1\r\nHost: {address}{authorization}");
        let (status, body) = exchange(&address, &head, "{}").await;
        assert_eq!((status, body.as_str()), (401, ""), "{authorization}");
    }

    let with_token = |line: &str, host: &str| {
        format!("{line} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}")
    };
    // A web page, or a name that a page made point here.
    let page = with_token("POST /mcp", &address) + "\r\nOrigin: https://example.com";
    assert_eq!(exchange(&address, &page, "{}").await.0, 403);
    let renamed = with_token("POST /mcp", "example.com");
    assert_eq!(exchange(&address, &renamed, "{}").await.0, 403);
    let elsewhere = with_token("POST /", &address);
    assert_eq!(exchange(&address, &elsewhere, "{}").await.0, 404);
    let get = with_token("GET /mcp", &address);
    assert_eq!(exchange(&address, &get, "").await.0, 405);
}

#[tokio::test]
async fn refuses_a_message_that_is_too_large() {
    let server = server().await;
    let access = server.open(SessionId::new("one")).expect("opens");
    let address = address(&access);
    let mut stream = TcpStream::connect(&address).await.expect("connects");
    // Said to be large: it is refused without waiting for it.
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {}\r\n\
         Content-Length: 2000000\r\n\r\n",
        access.server().token
    );
    stream.write_all(head.as_bytes()).await.expect("writes");
    stream
        .write_all(&vec![b' '; 1_100_000])
        .await
        .expect("writes");
    let mut answer = [0; 12];
    timeout(LIMIT, stream.read_exact(&mut answer))
        .await
        .expect("answers in time")
        .expect("reads");
    assert_eq!(&answer, b"HTTP/1.1 413");
}

/// Calls the tool that never ends.
async fn hang(access: &Access) -> TcpStream {
    let address = address(access);
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"hang"}}"#;
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {}\r\n\
         Content-Length: {}\r\n\r\n{body}",
        access.server().token,
        body.len()
    );
    let mut stream = TcpStream::connect(&address).await.expect("connects");
    stream.write_all(request.as_bytes()).await.expect("writes");
    // Long enough for the call to begin.
    tokio::time::sleep(Duration::from_millis(100)).await;
    stream
}

#[tokio::test]
async fn closing_a_session_ends_its_calls() {
    let server = server().await;
    let access = server.open(SessionId::new("one")).expect("opens");
    let mut stream = hang(&access).await;
    drop(access);
    let mut answer = [0; 12];
    timeout(LIMIT, stream.read_exact(&mut answer))
        .await
        .expect("ends in time")
        .expect("reads");
    assert_eq!(&answer, b"HTTP/1.1 401");
}

#[tokio::test]
async fn stopping_or_dropping_closes_everything() {
    for stop in [true, false] {
        let server = server().await;
        let access = server.open(SessionId::new("one")).expect("opens");
        let mut stream = hang(&access).await;
        if stop {
            server.stop().await;
            // Already gone when `stop` returns.
            assert!(TcpStream::connect(address(&access)).await.is_err());
        } else {
            drop(server);
        }
        let mut rest = Vec::new();
        // Closed or reset, but not left open.
        let _ = timeout(LIMIT, stream.read_to_end(&mut rest))
            .await
            .expect("the connection closes");
        assert!(rest.is_empty());
        assert!(TcpStream::connect(address(&access)).await.is_err());
    }
}

#[tokio::test]
async fn never_shows_the_token_when_debugging() {
    let server = server().await;
    let access = server.open(SessionId::new("one")).expect("opens");
    let shown = format!("{:?}", access.server());
    assert!(shown.contains("127.0.0.1"));
    assert!(!shown.contains(&access.server().token));
}
