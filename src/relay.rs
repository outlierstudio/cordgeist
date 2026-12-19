//! Ghosthand-style hosted relay. Agents dial out over HTTPS; remote MCP
//! clients reach one token-gated URL. The phone's host opens no ports and the
//! audit log carries no serials, paths, or bodies.
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub(crate) const MAX_REQUEST: usize = 256 * 1024;
pub(crate) const MAX_REPLY: usize = 8 * 1024 * 1024;
const MAX_PENDING: usize = 64;
const POLL_WAIT: Duration = Duration::from_secs(20);
const REPLY_WAIT: Duration = Duration::from_secs(120);
const RATE_LIMIT_PER_MINUTE: u32 = 120;

struct Pending {
    enqueued: Instant,
    dispatched: Option<u64>,
    method: String,
    path: String,
    headers: String,
    body: Vec<u8>,
    reply: tokio::sync::oneshot::Sender<(u16, String, Vec<u8>)>,
}

#[derive(Default)]
struct Queue {
    pending: VecDeque<Pending>,
    next_seq: u64,
}

struct State {
    agent_token: String,
    client_token: String,
    /// Memory-only keyed digest key, generated per run (AGENTS.md digest rule).
    key: [u8; 32],
    queue: Mutex<Queue>,
    wake: tokio::sync::Notify,
    limits: Mutex<HashMap<String, (u32, Instant)>>,
}

fn authorized(header: Option<&http::HeaderValue>, expected: &str, state: &State) -> bool {
    let Some(header) = header.and_then(|h| h.to_str().ok()) else {
        return false;
    };
    let Some(provided) = header.strip_prefix("Bearer ") else {
        return false;
    };
    // Compare through keyed digests so length and timing leak nothing.
    blake3::keyed_hash(&state.key, provided.as_bytes())
        == blake3::keyed_hash(&state.key, expected.as_bytes())
}

fn rate_ok(state: &State, who: &str) -> bool {
    let mut limits = state.limits.lock().unwrap();
    let entry = limits
        .entry(who.to_string())
        .or_insert((0, Instant::now() + Duration::from_secs(60)));
    if Instant::now() >= entry.1 {
        *entry = (0, Instant::now() + Duration::from_secs(60));
    }
    entry.0 += 1;
    entry.0 <= RATE_LIMIT_PER_MINUTE
}

fn audit(who: &str, request: u64, kind: &str, code: u16) {
    eprintln!("relay-audit who={who} req={request} kind={kind} code={code}");
}

fn full(
    status: u16,
    body: impl Into<bytes::Bytes>,
) -> http::Response<http_body_util::Full<bytes::Bytes>> {
    http::Response::builder()
        .status(status)
        .body(http_body_util::Full::new(body.into()))
        .unwrap()
}

pub(crate) fn blocked_header(name: &str) -> bool {
    ![
        "accept",
        "content-type",
        "mcp-session-id",
        "mcp-protocol-version",
        "last-event-id",
        "origin",
        "cache-control",
        "www-authenticate",
    ]
    .iter()
    .any(|allowed| name.eq_ignore_ascii_case(allowed))
}

fn reap_expired(queue: &mut Queue) {
    let now = Instant::now();
    queue.pending.retain(|pending| {
        let age = now.duration_since(pending.enqueued);
        // Undispatched requests die with their client's REPLY_WAIT window —
        // dropping the oneshot sender resolves the waiter to a 504. Dispatched
        // ones linger briefly so a late /t/reply still correlates.
        if pending.dispatched.is_some() {
            age < REPLY_WAIT + Duration::from_secs(30)
        } else {
            age < REPLY_WAIT
        }
    });
}

/// Collects a request body under the route limit. A declared Content-Length over the
/// cap is rejected up front; a lying or chunked body is cut off by `Limited`
/// so an authenticated caller cannot buffer unbounded memory.
async fn bounded_body(
    request: http::Request<hyper::body::Incoming>,
    limit: usize,
) -> Result<Vec<u8>, u16> {
    use http_body_util::BodyExt;
    let declared = request
        .headers()
        .get(http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    if declared.is_some_and(|len| len > limit) {
        return Err(413);
    }
    match http_body_util::Limited::new(request.into_body(), limit)
        .collect()
        .await
    {
        Ok(collected) => Ok(collected.to_bytes().to_vec()),
        Err(error) => Err(
            if error
                .downcast_ref::<http_body_util::LengthLimitError>()
                .is_some()
            {
                413
            } else {
                400
            },
        ),
    }
}

async fn handle(
    state: Arc<State>,
    request: http::Request<hyper::body::Incoming>,
) -> http::Response<http_body_util::Full<bytes::Bytes>> {
    let path = request.uri().path().to_string();
    let auth = request.headers().get(http::header::AUTHORIZATION).cloned();
    match path.as_str() {
        "/healthz" => full(200, "ok"),
        "/t/next" => {
            if !authorized(auth.as_ref(), &state.agent_token, &state) {
                audit("none", 0, "t/next", 401);
                return full(401, "unauthorized");
            }
            let who = "agent";
            if !rate_ok(&state, who) {
                audit(who, 0, "t/next", 429);
                return full(429, "rate-limited");
            }
            let deadline = Instant::now() + POLL_WAIT;
            loop {
                let found = {
                    let mut queue = state.queue.lock().unwrap();
                    reap_expired(&mut queue);
                    if let Some(index) = queue.pending.iter().position(|p| p.dispatched.is_none()) {
                        queue.next_seq += 1;
                        let id = queue.next_seq;
                        let pending = &mut queue.pending[index];
                        pending.dispatched = Some(id);
                        Some((
                            id,
                            pending.method.clone(),
                            pending.path.clone(),
                            pending.headers.clone(),
                            pending.body.clone(),
                        ))
                    } else {
                        None
                    }
                };
                match found {
                    Some((id, method, uri, headers, body)) => {
                        audit(who, id, "t/next", 200);
                        return http::Response::builder()
                            .status(200)
                            .header("x-req-id", id.to_string())
                            .header("x-req-method", method)
                            .header("x-req-path", uri)
                            .header("x-req-headers", headers)
                            .body(http_body_util::Full::new(bytes::Bytes::from(body)))
                            .unwrap();
                    }
                    None => {
                        if Instant::now() >= deadline {
                            return full(204, "");
                        }
                        if tokio::time::timeout(deadline - Instant::now(), state.wake.notified())
                            .await
                            .is_err()
                        {
                            return full(204, "");
                        }
                    }
                }
            }
        }
        "/t/reply" => {
            if !authorized(auth.as_ref(), &state.agent_token, &state) {
                audit("none", 0, "t/reply", 401);
                return full(401, "unauthorized");
            }
            let who = "agent";
            let id: u64 = request
                .headers()
                .get("x-req-id")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let status: u16 = request
                .headers()
                .get("x-req-status")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
                .filter(|status| (200..=599).contains(status))
                .unwrap_or(502);
            let headers = request
                .headers()
                .get("x-req-headers")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("[]")
                .to_string();
            let body = match bounded_body(request, MAX_REPLY).await {
                Ok(body) => body,
                Err(code) => return full(code, if code == 413 { "too-large" } else { "body" }),
            };
            let found = {
                let mut queue = state.queue.lock().unwrap();
                queue
                    .pending
                    .iter()
                    .position(|p| p.dispatched == Some(id))
                    .and_then(|position| queue.pending.remove(position))
            };
            let Some(pending) = found else {
                audit(who, id, "t/reply", 404);
                return full(404, "unknown-request");
            };
            let _ = pending.reply.send((status, headers, body));
            audit(who, id, "t/reply", status);
            full(200, "ok")
        }
        "/mcp" => {
            if !authorized(auth.as_ref(), &state.client_token, &state) {
                audit("none", 0, "mcp", 401);
                return full(401, "unauthorized");
            }
            let who = "client";
            if !rate_ok(&state, who) {
                audit(who, 0, "mcp", 429);
                return full(429, "rate-limited");
            }
            let method = request.method().to_string();
            let uri = request
                .uri()
                .path_and_query()
                .map(|path| path.as_str().to_string())
                .unwrap_or_else(|| "/mcp".into());
            let headers = serde_json::to_string(
                &request
                    .headers()
                    .iter()
                    .filter(|(name, _)| !blocked_header(name.as_str()))
                    .filter_map(|(name, value)| {
                        value
                            .to_str()
                            .ok()
                            .map(|v| (name.as_str().to_string(), v.to_string()))
                    })
                    .collect::<Vec<(String, String)>>(),
            )
            .unwrap_or_else(|_| "[]".into());
            let body = match bounded_body(request, MAX_REQUEST).await {
                Ok(body) => body,
                Err(code) => return full(code, if code == 413 { "too-large" } else { "body" }),
            };
            let (tx, rx) = tokio::sync::oneshot::channel();
            {
                let mut queue = state.queue.lock().unwrap();
                reap_expired(&mut queue);
                if queue.pending.len() >= MAX_PENDING {
                    audit(who, 0, "mcp", 429);
                    return full(429, "queue-full");
                }
                queue.pending.push_back(Pending {
                    enqueued: Instant::now(),
                    dispatched: None,
                    method,
                    path: uri,
                    headers,
                    body,
                    reply: tx,
                });
            }
            state.wake.notify_one();
            match tokio::time::timeout(REPLY_WAIT, rx).await {
                Ok(Ok((status, headers, body))) => {
                    audit(who, 0, "mcp", status);
                    let mut response = http::Response::builder().status(status);
                    if let Ok(parsed) = serde_json::from_str::<Vec<(String, String)>>(&headers) {
                        for (name, value) in parsed {
                            if blocked_header(name.as_str()) {
                                continue;
                            }
                            if let Ok(value) = http::HeaderValue::from_str(&value) {
                                response = response.header(&name, value);
                            }
                        }
                    }
                    response
                        .body(http_body_util::Full::new(bytes::Bytes::from(body)))
                        .unwrap()
                }
                _ => {
                    audit(who, 0, "mcp", 504);
                    full(504, "agent-timeout")
                }
            }
        }
        _ => full(404, "not-found"),
    }
}

/// Serves the relay on `bind` (typically 0.0.0.0:$PORT behind a TLS edge).
/// Both tokens come from the environment; the process fails without them.
pub async fn serve(bind: &str) -> std::io::Result<()> {
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|_| std::io::Error::other("rng"))?;
    let agent_token = std::env::var("CORDGEIST_RELAY_AGENT_TOKEN")
        .map_err(|_| std::io::Error::other("CORDGEIST_RELAY_AGENT_TOKEN unset"))?;
    let client_token = std::env::var("CORDGEIST_RELAY_CLIENT_TOKEN")
        .map_err(|_| std::io::Error::other("CORDGEIST_RELAY_CLIENT_TOKEN unset"))?;
    if agent_token == client_token
        || [&agent_token, &client_token].iter().any(|token| {
            token.is_empty() || token.len() > 256 || !token.bytes().all(|b| b.is_ascii_graphic())
        })
    {
        return Err(std::io::Error::other(
            "Use distinct nonempty relay tokens without whitespace",
        ));
    }
    let state = Arc::new(State {
        agent_token,
        client_token,
        key,
        queue: Mutex::new(Queue::default()),
        wake: tokio::sync::Notify::new(),
        limits: Mutex::new(HashMap::new()),
    });
    let addr: SocketAddr = bind
        .parse()
        .map_err(|_| std::io::Error::other("invalid bind address"))?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    eprintln!("cordgeist-relay {}", listener.local_addr()?);
    let connections = Arc::new(tokio::sync::Semaphore::new(MAX_PENDING + 4));
    loop {
        let (socket, _) = listener.accept().await?;
        let Ok(permit) = connections.clone().try_acquire_owned() else {
            continue;
        };
        let state = state.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let io = hyper_util::rt::TokioIo::new(socket);
            let service = hyper::service::service_fn(move |request| {
                let state = state.clone();
                async move { Ok::<_, std::convert::Infallible>(handle(state, request).await) }
            });
            let connection = hyper::server::conn::http1::Builder::new()
                .keep_alive(false)
                .serve_connection(io, service);
            let _ = tokio::time::timeout(REPLY_WAIT + Duration::from_secs(10), connection).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> State {
        State {
            agent_token: "a".into(),
            client_token: "c".into(),
            key: [0x5a; 32],
            queue: Mutex::new(Queue::default()),
            wake: tokio::sync::Notify::new(),
            limits: Mutex::new(HashMap::new()),
        }
    }

    #[test]
    fn bearer_comparison_is_keyed_digest_and_rejects_wrong_schemes() {
        let state = test_state();
        let ok = http::HeaderValue::from_static("Bearer token-value");
        assert!(authorized(Some(&ok), "token-value", &state));
        let bad = http::HeaderValue::from_static("Basic token-value");
        assert!(!authorized(Some(&bad), "token-value", &state));
        assert!(!authorized(None, "token-value", &state));
        let wrong = http::HeaderValue::from_static("Bearer other");
        assert!(!authorized(Some(&wrong), "token-value", &state));
    }

    #[test]
    fn rate_limiter_enforces_the_window() {
        let state = test_state();
        for _ in 0..RATE_LIMIT_PER_MINUTE {
            assert!(rate_ok(&state, "client"));
        }
        assert!(!rate_ok(&state, "client"));
        assert!(rate_ok(&state, "agent"));
    }

    #[test]
    fn relay_boundary_headers_are_blocked_in_both_directions() {
        for name in [
            "host",
            "authorization",
            "content-length",
            "connection",
            "transfer-encoding",
            "x-req-id",
            "Authorization",
            "X-Req-Id",
            "proxy-authorization",
            "cookie",
            "set-cookie",
        ] {
            assert!(blocked_header(name));
        }
        assert!(!blocked_header("mcp-session-id"));
        assert!(!blocked_header("content-type"));
    }
}
