//! The HTTP server and the tokens of its sessions.

use std::{
    collections::HashMap,
    convert::Infallible,
    fmt::Write,
    io,
    net::{Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request, Response, StatusCode,
    body::Incoming,
    header::{ALLOW, AUTHORIZATION, CONTENT_TYPE, HOST, HeaderValue, ORIGIN},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use kira_core::{SessionId, ToolServer};
use sha2::{Digest, Sha256};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{Semaphore, watch},
    task::{JoinHandle, JoinSet},
    time::{sleep, timeout},
};

use crate::{
    Tools,
    protocol::{self, Reply},
};

const PATH: &str = "/mcp";
/// The largest message accepted.
const MAX_BODY: usize = 1024 * 1024;
/// How long a message can take to arrive.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Connections open at once; more wait.
const MAX_CONNECTIONS: usize = 128;
/// Pause after the system refuses a connection, such as when no more files can be opened.
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

/// A token as it is kept: only its hash. Finding it takes no longer the more of it is right.
type Key = [u8; 32];

/// A session that can use the tools.
struct Client {
    session: SessionId,
    /// Closes when its access ends.
    open: watch::Receiver<()>,
}

type Clients = Arc<Mutex<HashMap<Key, Client>>>;

fn lock(clients: &Clients) -> MutexGuard<'_, HashMap<Key, Client>> {
    clients.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The access of one session. Dropping it makes its token useless and ends the calls in progress.
pub struct Access {
    server: ToolServer,
    key: Key,
    clients: Clients,
    _open: watch::Sender<()>,
}

impl Access {
    /// What the agent needs to connect.
    pub fn server(&self) -> &ToolServer {
        &self.server
    }
}

impl Drop for Access {
    fn drop(&mut self) {
        lock(&self.clients).remove(&self.key);
    }
}

/// The running server. Dropping it ends it and closes its connections.
pub struct Server {
    address: SocketAddr,
    clients: Clients,
    task: JoinHandle<()>,
}

impl Server {
    /// Starts listening, only on this computer and on a free port.
    ///
    /// # Errors
    ///
    /// Fails if no port can be opened.
    pub async fn start(tools: Arc<dyn Tools>) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = listener.local_addr()?;
        let clients = Clients::default();
        let endpoint = Arc::new(Endpoint {
            host: address.to_string(),
            clients: Arc::clone(&clients),
            tools,
        });
        Ok(Self {
            address,
            clients,
            task: tokio::spawn(accept(listener, endpoint)),
        })
    }

    /// Gives a session access, with a token of its own.
    ///
    /// # Errors
    ///
    /// Fails if the system gives no random numbers.
    pub fn open(&self, session: SessionId) -> io::Result<Access> {
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(io::Error::other)?;
        let token = secret.iter().fold(String::new(), |mut text, byte| {
            // Writing to a string cannot fail.
            let _ = write!(text, "{byte:02x}");
            text
        });
        let key = Sha256::digest(&token).into();
        let (sender, open) = watch::channel(());
        lock(&self.clients).insert(key, Client { session, open });
        Ok(Access {
            server: ToolServer {
                url: format!("http://{}{PATH}", self.address),
                token,
            },
            key,
            clients: Arc::clone(&self.clients),
            _open: sender,
        })
    }

    /// Stops listening and closes every connection, before returning.
    pub async fn stop(mut self) {
        self.task.abort();
        // Fails because it was cancelled.
        let _ = (&mut self.task).await;
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Serves connections until its task is aborted, which ends them too.
async fn accept(listener: TcpListener, endpoint: Arc<Endpoint>) {
    let places = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut connections = JoinSet::new();
    // Never closed, so there is always a place in the end.
    while let Ok(place) = Arc::clone(&places).acquire_owned().await {
        let stream = loop {
            tokio::select! {
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => break stream,
                    Err(_) => sleep(ACCEPT_PAUSE).await,
                },
                // Forgets those that ended.
                Some(_) = connections.join_next() => {}
            }
        };
        let endpoint = Arc::clone(&endpoint);
        connections.spawn(async move {
            serve(stream, &endpoint).await;
            drop(place);
        });
    }
}

async fn serve(stream: TcpStream, endpoint: &Endpoint) {
    let service =
        service_fn(|request| async move { Ok::<_, Infallible>(endpoint.answer(request).await) });
    // A connection that breaks matters only to the agent, which opens another.
    let _ = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(READ_TIMEOUT)
        .serve_connection(TokioIo::new(stream), service)
        .await;
}

struct Endpoint {
    /// The address, as requests must name it.
    host: String,
    clients: Clients,
    tools: Arc<dyn Tools>,
}

impl Endpoint {
    async fn answer(&self, request: Request<Incoming>) -> Response<Full<Bytes>> {
        let headers = request.headers();
        // Before anything else, so that nothing is said to whoever has no token.
        let Some((session, mut open)) = self.client(headers.get(AUTHORIZATION)) else {
            return status(StatusCode::UNAUTHORIZED);
        };
        // Agents are no web pages: a page could only get here by deceiving the browser.
        let host = headers.get(HOST).map(HeaderValue::as_bytes);
        if headers.contains_key(ORIGIN) || host != Some(self.host.as_bytes()) {
            return status(StatusCode::FORBIDDEN);
        }
        if request.uri().path() != PATH {
            return status(StatusCode::NOT_FOUND);
        }
        if request.method() != Method::POST {
            // There is nothing to stream, and no MCP session to end.
            let mut response = status(StatusCode::METHOD_NOT_ALLOWED);
            let allowed = HeaderValue::from_static("POST");
            response.headers_mut().insert(ALLOW, allowed);
            return response;
        }
        let body = Limited::new(request.into_body(), MAX_BODY).collect();
        let body = match timeout(READ_TIMEOUT, body).await {
            Ok(Ok(body)) => body.to_bytes(),
            Ok(Err(_)) => return status(StatusCode::PAYLOAD_TOO_LARGE),
            Err(_) => return status(StatusCode::REQUEST_TIMEOUT),
        };
        let reply = tokio::select! {
            reply = protocol::handle(self.tools.as_ref(), &session, &body) => reply,
            // Nothing is sent: it fails when the access ends.
            _ = open.changed() => return status(StatusCode::UNAUTHORIZED),
        };
        match reply {
            Reply::Answer(answer) => json(StatusCode::OK, &answer),
            Reply::Accepted => status(StatusCode::ACCEPTED),
            Reply::Invalid(answer) => json(StatusCode::BAD_REQUEST, &answer),
        }
    }

    /// The session of a token.
    fn client(
        &self,
        authorization: Option<&HeaderValue>,
    ) -> Option<(SessionId, watch::Receiver<()>)> {
        let token = authorization?.as_bytes().strip_prefix(b"Bearer ")?;
        let key: Key = Sha256::digest(token).into();
        let clients = lock(&self.clients);
        let client = clients.get(&key)?;
        Some((client.session.clone(), client.open.clone()))
    }
}

fn status(code: StatusCode) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::default());
    *response.status_mut() = code;
    response
}

fn json(code: StatusCode, body: &serde_json::Value) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::from(body.to_string()));
    *response.status_mut() = code;
    let kind = HeaderValue::from_static("application/json");
    response.headers_mut().insert(CONTENT_TYPE, kind);
    response
}
