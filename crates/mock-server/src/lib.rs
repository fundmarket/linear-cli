//! A scripted HTTP server for tests.
//!
//! It works at the level of the connection so that tests can also cut a
//! response short, drop a connection or leave a request unanswered.

use std::collections::VecDeque;
use std::io;
use std::net::Ipv4Addr;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::Mutex;
use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::net::TcpListener;
use tokio::net::TcpStream;

/// The URL of an address that refuses connections.
///
/// Port 1 is assigned to tcpmux, which is hardly ever run, and lies below the
/// range the OS picks ports from, so no other test's server can be on it.
pub const REFUSING_URL: &str = "http://127.0.0.1:1";

/// What the server does once it has read a whole request.
#[derive(Debug, Clone)]
pub enum Reply {
    /// Sends a complete response.
    Response { status: u16, body: String },
    /// Announces a longer body than it sends, then closes the connection.
    Truncated { body: String },
    /// Closes the connection without a response.
    Disconnect,
    /// Calls `on_request`, then leaves the request unanswered.
    Hang { on_request: fn() },
}

impl Reply {
    /// A complete response with status 200.
    pub fn ok(body: impl Into<String>) -> Self {
        Self::Response {
            status: 200,
            body: body.into(),
        }
    }
}

/// A request the server received.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    /// Names are in lower case.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Request {
    /// The value of the first header called `name`, which must be in lower case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Default)]
struct State {
    replies: VecDeque<Reply>,
    requests: Vec<Request>,
}

/// A server on 127.0.0.1 that gives each request the next of its replies.
///
/// It runs on the runtime it was started on, until that shuts down.
pub struct MockServer {
    address: SocketAddr,
    state: Arc<Mutex<State>>,
}

impl MockServer {
    /// Starts a server. Requests beyond the last of `replies` are recorded and
    /// answered with status 500.
    pub async fn start(replies: impl IntoIterator<Item = Reply>) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let state = Arc::new(Mutex::new(State {
            replies: replies.into_iter().collect(),
            requests: Vec::new(),
        }));
        tokio::spawn(accept(listener, Arc::clone(&state)));
        Self { address, state }
    }

    /// The server's URL, without a trailing slash.
    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The requests received so far, oldest first.
    pub fn requests(&self) -> Vec<Request> {
        self.state.lock().unwrap().requests.clone()
    }
}

async fn accept(listener: TcpListener, state: Arc<Mutex<State>>) {
    while let Ok((stream, _)) = listener.accept().await {
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            // The client may close the connection at any point.
            let _ = serve(stream, &state).await;
        });
    }
}

/// Answers the requests on a connection until either side closes it.
async fn serve(stream: TcpStream, state: &Mutex<State>) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    while let Some(request) = read_request(&mut stream).await? {
        let reply = {
            let mut state = state.lock().unwrap();
            state.requests.push(request);
            state.replies.pop_front()
        };
        match reply {
            Some(Reply::Response { status, body }) => {
                write_response(&mut stream, status, body.len(), &body).await?;
            }
            Some(Reply::Truncated { body }) => {
                return write_response(&mut stream, 200, body.len() + 1, &body).await;
            }
            Some(Reply::Disconnect) => return Ok(()),
            Some(Reply::Hang { on_request }) => {
                on_request();
                std::future::pending::<()>().await;
            }
            None => {
                let body = "no reply left for this request";
                write_response(&mut stream, 500, body.len(), body).await?;
            }
        }
    }
    Ok(())
}

/// Reads a request with a `Content-Length` body, or `None` if the client
/// closed the connection instead of sending another.
async fn read_request(stream: &mut BufReader<TcpStream>) -> io::Result<Option<Request>> {
    let mut request_line = String::new();
    if stream.read_line(&mut request_line).await? == 0 {
        return Ok(None);
    }
    let mut words = request_line.split_whitespace().map(str::to_owned);
    let method = words.next().unwrap_or_default();
    let path = words.next().unwrap_or_default();

    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        stream.read_line(&mut line).await?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
    }

    let mut request = Request {
        method,
        path,
        headers,
        body: String::new(),
    };
    let length = request
        .header("content-length")
        .map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await?;
    request.body = String::from_utf8(body).unwrap();
    Ok(Some(request))
}

async fn write_response(
    stream: &mut BufReader<TcpStream>,
    status: u16,
    content_length: usize,
    body: &str,
) -> io::Result<()> {
    let response = format!("HTTP/1.1 {status} \r\ncontent-length: {content_length}\r\n\r\n{body}");
    stream.write_all(response.as_bytes()).await?;
    stream.flush().await
}
