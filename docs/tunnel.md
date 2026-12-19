# Exposing `cordgeist mcp remote` over a tunnel

`cordgeist mcp remote` binds an authenticated streamable-HTTP MCP endpoint to
loopback only. It never listens on a public interface [measured]. To reach it
from a remote agent you terminate TLS in a tunnel of your choice. Two
documented options are Cloudflare Tunnel (`cloudflared`) and Tailscale Funnel.
`cordgeist relay`/`cordgeist remote` (docs/remote.md) is the alternative where
the host dials out and nothing is exposed directly at all.

Common prerequisites:

```sh
cordgeist daemon start
cordgeist mcp remote --bind 127.0.0.1:8080 --token-file "$RUNTIME/remote-token"
```

The token file is private to the daemon runtime directory. Remote clients must
send `Authorization: Bearer <token>`; the value in the file is the bearer
credential. Treat it as a secret — never commit it, never log it.

## Option A — Cloudflare Tunnel (cloudflared)

Quick tunnel (ephemeral URL, good for evaluation):

```sh
cloudflared tunnel --url http://127.0.0.1:8080
```

cloudflared prints a `https://<random>.trycloudflare.com` URL. That URL plus
the bearer token is the remote MCP endpoint.

Named tunnel (stable URL, requires a Cloudflare account and a zone):

```sh
cloudflared tunnel login
cloudflared tunnel create cordgeist
cloudflared tunnel route dns cordgeist mcp.example.com
```

`~/.cloudflared/config.yml`:

```yaml
tunnel: cordgeist
credentials-file: /home/<you>/.cloudflared/<tunnel-id>.json
ingress:
  - hostname: mcp.example.com
    service: http://127.0.0.1:8080
  - service: http_status:404
```

```sh
cloudflared tunnel run cordgeist
```

Free tier covers both quick and named tunnels for a single hostname
[inferred from Cloudflare's published Zero Trust free plan; verify current
terms before relying on them].

## Option B — Tailscale Funnel

Requires a tailnet with Funnel enabled in the ACL policy. The daemon host joins
the tailnet, then Funnel exposes the loopback port over TLS:

```sh
tailscale up
tailscale funnel --bg --https=443 http://127.0.0.1:8080
tailscale funnel status   # prints the public https://<host>.<tailnet>.ts.net URL
```

Funnel exposes the port to the public internet (unlike `tailscale serve`, which
stays inside the tailnet). Keep the bearer token mandatory — Funnel provides
transport and TLS, not application auth [measured: the adapter always requires
the bearer token].

## Choosing

- Hosted relay (`cordgeist relay`/`remote`): the phone host can sit behind
  CGNAT or firewalls that block even tunnel daemons; the relay is the single
  public surface.
- cloudflared quick tunnel: fastest to try; URL changes each run.
- cloudflared named tunnel: stable public hostname, no inbound ports.
- Tailscale Funnel: stable URL, machine identity via tailnet; requires Tailscale
  on the host.

## Evidence

- Measured: `mcp remote` binds loopback only and requires the bearer token;
  CLI surface verified from `--help`.
- Inferred: cloudflared and Tailscale Funnel commands reflect documented
  vendor usage; they were not executed in this environment (no tunnel
  credentials, no public exposure permitted).
