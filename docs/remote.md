# Remote access (relay + dialer)

Cordgeist's remote mode follows the Ghosthand model: the phone's host makes only
outbound connections, and remote agents reach it through one MCP URL behind a
login. Nothing listens on the phone's network.

```
 remote agent                 hosted relay               phone's host
 (Grok Bot, Cursor,       (cordgeist relay,          (cordgeist remote,
  Claude, any MCP            one public URL              outbound only,
  HTTP client)                 w/ TLS at the edge)       no open ports)
      |                            |                          |
      |-- POST /mcp (bearer) ----->|                          |
      |                            |<-- GET /t/next (bearer) -|
      |                            |-- req (method,path,body)>|
      |                            |                          |-> loopback rmcp
      |                            |<-- POST /t/reply --------|
      |<----- MCP response --------|                          |
```

The relay is a dumb authenticated pipe. All MCP semantics — sessions, tool
catalogue, device leases — live on the daemon host inside the existing rmcp
adapter; the relay never parses a body.

## Pieces

- `cordgeist relay --bind 0.0.0.0:PORT` — the hosted pipe. Reads
  `CORDGEIST_RELAY_AGENT_TOKEN` (daemon side) and
  `CORDGEIST_RELAY_CLIENT_TOKEN` (remote client side) from the environment.
- `cordgeist remote --relay https://HOST --token-file FILE` — the dialer.
  Serves the existing token-gated rmcp streamable-HTTP adapter on an ephemeral
  loopback listener, then long-polls the relay and bridges each request to it.
  Reads `CORDGEIST_RELAY_TOKEN` (the agent token) from the environment.
- `cordgeist mcp remote --bind ADDR --token-file FILE` — unchanged: the same
  loopback adapter, for when you bring your own tunnel (see below).

## Wire format

- `POST /mcp` (client token): body + selected headers are enqueued; the relay
  holds the request open up to 120 s awaiting a reply. `429` when the client
  token exceeds 120 requests/minute.
- `POST /t/next` (agent token): long-polls up to 20 s for the next request and
  marks it `dispatched`. Returns `x-req-id`, `x-req-method`, `x-req-path`,
  `x-req-headers` (JSON array of filtered header pairs) and the raw body.
- `POST /t/reply` (agent token): `x-req-id`, `x-req-status`, `x-req-headers`,
  body. Resolves the waiting `/mcp` request.
- `GET /healthz`: `200 ok` for platform health checks (unauthenticated, no data).

Requests expire after 120 s undispatched; the dialer gets `204` when the queue
is empty. Requests are capped at 256 KiB and replies at 8 MiB. The queue holds up to 64 requests.
Hop-by-hop and sensitive headers (`host`, `authorization`, `content-length`,
`connection`, `transfer-encoding`, `x-req-*`) are stripped both ways.

## Authentication and audit

Bearer comparison is digest-compared (timing- and length-safe). The audit log
emits `relay-audit who=<agent|client|none> req=<id> kind=<endpoint> code=<status>`
— never serials, paths, bodies, or token material.

Tokens are generated once and stored only as environment variables:

```sh
head -c 32 /dev/urandom | base64   # agent token
head -c 32 /dev/urandom | base64   # client token
```

## Deploying the relay (free tier, <= ~$5 total)

Any host that runs one small binary behind TLS works. The relay terminates on
its `--bind` port; TLS is provided by the platform edge (Fly, Render, Railway)
or by a tunnel terminator (cloudflared). No database, no state.

Fly.io example (fits the shared free allowance):

```toml
# fly.toml — the Cordgeist binary is built with cargo build --locked
app = "cordgeist-relay"
[env]
  # CORDGEIST_RELAY_AGENT_TOKEN / CORDGEIST_RELAY_CLIENT_TOKEN are set with
  # `fly secrets set`, never in this file.
[[services]]
  internal_port = 8080
  protocol = "tcp"
  [[services.ports]]
    port = 443
    handlers = ["tls", "http"]
```

```sh
cordgeist relay --bind 0.0.0.0:8080
fly secrets set CORDGEIST_RELAY_AGENT_TOKEN=... CORDGEIST_RELAY_CLIENT_TOKEN=...
fly deploy
```

Nothing is deployed without the owner's explicit yes. Cost stays at the free
allowance for a single always-on micro VM (measured: zero at writing;
inferred: remains $0 within current free-tier terms, which providers can
change).

## Dialing out from the phone's host

```sh
cordgeist daemon start
CORDGEIST_RELAY_TOKEN='<agent token>' \
  cordgeist remote --relay https://cordgeist-relay.fly.dev \
                   --token-file "$RUNTIME/remote-token"
```

The dialer retries the poll loop with capped backoff (250 ms to 15 s) so the
relay can restart or redeploy without losing the link.

## Connecting a remote agent

Give the agent one URL and the client token:

- URL: `https://cordgeist-relay.fly.dev/mcp`
- Header: `Authorization: Bearer <client token>`

The streamable-HTTP MCP endpoint (sessions via `Mcp-Session-Id`, SSE framing,
`Accept: application/json, text/event-stream`) survives the pipe unchanged —
request headers and reply headers are forwarded as JSON.

## Self-hosted alternative: bring your own tunnel

Skip `cordgeist relay` entirely:

```sh
cordgeist mcp remote --bind 127.0.0.1:8080 --token-file "$RUNTIME/remote-token"
cloudflared tunnel --url http://127.0.0.1:8080      # or Tailscale Funnel
```

Point the agent at the tunnel's HTTPS URL with the token-file bearer value.
The adapter still binds loopback only [measured]; the tunnel carries TLS and
public reachability.

## Owner deployment checklist

Deployment is not part of the software gate and requires explicit owner approval.
Use two independent random tokens, store them only in the platform secret store
and the host environment, and never place them in files committed to the repo.
Before use, verify the TLS URL, `GET /healthz`, audit output redaction, token
rotation, relay restart recovery, and one safe hardware action through the
remote client. Rotate tokens after any personnel/device/hosting change or
possible exposure; rotation means replacing both platform secrets, restarting
the relay/dialer, confirming old tokens fail, and updating only the intended
remote client.

## Evidence

- Measured: both binaries compile under `cargo build --locked`; relay auth,
  rate limiter, queue semantics and boundary-header filtering are unit-tested.
  On the local v2 review branch, one loopback relay<->dialer smoke completed
  MCP initialize plus a daemon-backed `mobile_list_available_devices` call.
- Inferred: a deployed relay, a real cloud-bot login and phone hardware control
  through this path remain untested and gated on the owner's approval.
