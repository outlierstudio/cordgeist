//! Daemon-side dialer for the hosted relay. Runs the loopback MCP adapter
//! and bridges queued relay requests to it. Everything here is outbound:
//! the phone's host opens no ports and the relay token stays in memory only.
use std::{path::PathBuf, time::Duration};

const NEXT_TIMEOUT: Duration = Duration::from_secs(25);
const LOCAL_TIMEOUT: Duration = Duration::from_secs(115);
const BACKOFF_MAX: Duration = Duration::from_secs(15);
use crate::relay::{MAX_REPLY, MAX_REQUEST, blocked_header};

async fn bounded_bytes(mut response: reqwest::Response, limit: usize) -> Option<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|len| len > limit as u64)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > limit - body.len() {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(body)
}

/// Runs `cordgeist remote`: a loopback MCP adapter plus the outbound bridge.
/// `--relay` is the relay's base URL; the agent token comes from
/// `CORDGEIST_RELAY_TOKEN`, never from argv or logs.
pub async fn run(
    runtime: PathBuf,
    socket_token_file: PathBuf,
    relay: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let url = reqwest::Url::parse(relay).map_err(|_| "relay must be an http(s) URL")?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
        || url.host().is_none()
    {
        return Err("relay requires a bare origin without credentials".into());
    }
    let relay = url.origin().ascii_serialization();
    // The agent bearer and all MCP traffic ride on this URL: plaintext is only
    // acceptable when the peer is loopback (e.g. a local test relay).
    let cleartext_ok = url.scheme() == "http"
        && matches!(
            url.host_str(),
            Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
        );
    if url.scheme() != "https" && !cleartext_ok {
        return Err("relay must use https; http is allowed only for a loopback relay".into());
    }
    let agent_token =
        std::env::var("CORDGEIST_RELAY_TOKEN").map_err(|_| "CORDGEIST_RELAY_TOKEN unset")?;
    let local_token = String::from_utf8(crate::mcp::read_token(&socket_token_file)?)
        .map_err(|_| "token file is not UTF-8")?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let local = format!("http://{}", listener.local_addr()?);
    {
        let runtime = runtime.clone();
        tokio::spawn(async move {
            if let Err(error) =
                crate::mcp::serve_remote_listener(runtime, listener, &socket_token_file).await
            {
                eprintln!("remote-local-error {error}");
            }
        });
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(NEXT_TIMEOUT + Duration::from_secs(10))
        .build()?;
    let mut backoff = Duration::from_millis(250);
    eprintln!("cordgeist-remote local={local}");
    loop {
        match client
            .post(format!("{relay}/t/next"))
            .bearer_auth(&agent_token)
            .timeout(NEXT_TIMEOUT)
            .send()
            .await
        {
            Ok(response) if response.status() == 200 => {
                backoff = Duration::from_millis(250);
                let id = response
                    .headers()
                    .get("x-req-id")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_string();
                let method = response
                    .headers()
                    .get("x-req-method")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_string();
                let path = response
                    .headers()
                    .get("x-req-path")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_string();
                let headers = response
                    .headers()
                    .get("x-req-headers")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("[]")
                    .to_string();
                let Some(body) = bounded_bytes(response, MAX_REQUEST).await else {
                    continue;
                };
                let (status, out_headers, out_body) = forward(
                    &client,
                    &local,
                    &local_token,
                    &method,
                    &path,
                    &headers,
                    body.into(),
                )
                .await;
                let _ = client
                    .post(format!("{relay}/t/reply"))
                    .bearer_auth(&agent_token)
                    .header("x-req-id", &id)
                    .header("x-req-status", status.to_string())
                    .header("x-req-headers", &out_headers)
                    .body(out_body)
                    .send()
                    .await;
            }
            Ok(response) if response.status() == 204 => continue,
            Ok(response) => {
                eprintln!("remote-poll status={}", response.status().as_u16());
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(BACKOFF_MAX);
            }
            Err(_) => {
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(BACKOFF_MAX);
            }
        }
    }
}

/// Forwards one queued request to the loopback MCP adapter and packs the
/// status, filtered response headers, and body for the relay.
async fn forward(
    client: &reqwest::Client,
    local: &str,
    local_token: &str,
    method: &str,
    path: &str,
    headers_json: &str,
    body: bytes::Bytes,
) -> (u16, String, Vec<u8>) {
    let method = match (method, path) {
        ("POST", "/mcp") => reqwest::Method::POST,
        ("GET", "/mcp") => reqwest::Method::GET,
        ("DELETE", "/mcp") => reqwest::Method::DELETE,
        _ => return (400, "[]".into(), Vec::new()),
    };
    let mut outbound = client
        .request(method, format!("{local}/mcp"))
        .timeout(LOCAL_TIMEOUT)
        // The local adapter authenticates with its own token file; the remote
        // client's relay bearer is never forwarded.
        .bearer_auth(local_token)
        .body(body);
    if let Ok(headers) = serde_json::from_str::<Vec<(String, String)>>(headers_json) {
        for (name, value) in headers {
            if blocked_header(name.as_str()) {
                continue;
            }
            if let Ok(name) = reqwest::header::HeaderName::from_bytes(name.as_bytes())
                && let Ok(value) = reqwest::header::HeaderValue::from_str(&value)
            {
                outbound = outbound.header(name, value);
            }
        }
    }
    match outbound.send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            let headers: Vec<(String, String)> = response
                .headers()
                .iter()
                .filter(|(name, _)| !blocked_header(name.as_str()))
                .filter_map(|(name, value)| {
                    value
                        .to_str()
                        .ok()
                        .map(|v| (name.as_str().to_string(), v.to_string()))
                })
                .collect();
            let out = serde_json::to_string(&headers).unwrap_or_else(|_| "[]".into());
            match bounded_bytes(response, MAX_REPLY).await {
                Some(body) => (status, out, body),
                None => (502, "[]".into(), b"reply unavailable or too large".to_vec()),
            }
        }
        Err(_) => (502, "[]".into(), Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dialer_rejects_non_mcp_routes_before_forwarding() {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for (method, path) in [("POST", "/other"), ("POST", "/mcp?q=1"), ("PUT", "/mcp")] {
            let (status, _, _) = forward(
                &client,
                "invalid",
                "",
                method,
                path,
                "[]",
                bytes::Bytes::new(),
            )
            .await;
            assert_eq!(status, 400);
        }
    }
}

#[cfg(test)]
mod response_tests {
    use super::*;

    #[tokio::test]
    async fn oversize_reply_is_rejected_during_forwarding() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let local = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0; 2048];
            assert!(stream.read(&mut buf).await.unwrap() > 0);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8388609\r\n\r\n")
                .await
                .unwrap();
            let _ = stream.write_all(&vec![0; 8388609]).await;
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let (status, _, body) = forward(
            &client,
            &local,
            "",
            "POST",
            "/mcp",
            "[]",
            bytes::Bytes::new(),
        )
        .await;
        assert_eq!(status, 502);
        assert!(body.len() < 1024);
        server.await.unwrap();
    }
}
