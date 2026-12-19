---
name: cordgeist-shell
description: Drive an Android phone through the Cordgeist CLI (acquire a lease, screenshot, tap/swipe/hold/type/key, check receipts, release). Use when an agent must inspect or control an attached Android device from a shell, or connect a remote agent through the hosted relay.
---

# Cordgeist shell skill

Cordgeist is a local daemon that owns the phone. All interaction goes through
the `cordgeist` CLI over a private Unix socket — there is no open network API
on the host unless you explicitly use `remote`/`mcp remote` + a tunnel or
relay (see docs/remote.md and docs/tunnel.md).

## Golden rules (from the daemon's invariants — do not work around them)

- Every mutating command needs a **lease file** and a current **frame id**.
  Re-read the frame after every observation; a stale frame returns
  `receipt-expired` / `frame-expired`.
- Exit codes: `0` success, `2` rejected/prerequisite missing, `3` reply lost
  or `process-timeout` — after a 3, run `action status --seq N` before
  retrying; the action may already have run. Never blindly repeat.
- `--deadline-ms` defaults to 1200. Raise it for slow devices, do not retry
  in a tight loop.
- `type` reads text from **stdin** (`--stdin`) and never echoes or logs it —
  use it for credentials too.
- `--json` prints one JSON value on stdout; diagnostics stay on stderr. JSON
  output redacts `credential`, `text`, `base64`, `serial`, `product`.
- Backend named `fake-software-only` is a labeled synthetic device — never
  treat its results as real-device evidence.

## Workflow

```sh
export RUNTIME=/path/to/runtime          # private dir, mode 0700
cordgeist --runtime "$RUNTIME" daemon start
cordgeist --runtime "$RUNTIME" doctor    # prerequisites; not a phone check
cordgeist --runtime "$RUNTIME" list      # pick device id (multi-phone)
```

Acquire a lease (writes a lease file you pass to every later command):

```sh
cordgeist --runtime "$RUNTIME" acquire \
  --device <DEVICE_ID> --reason "why you need it" \
  --lease-file "$RUNTIME/lease.json" --json
```

Observe, then act against the frame the screenshot returned:

```sh
cordgeist --runtime "$RUNTIME" screenshot \
  --lease-file "$RUNTIME/lease.json" --output "$RUNTIME/shot.png" --json
# -> note the frame id in the JSON receipt

cordgeist --runtime "$RUNTIME" tap \
  --lease-file "$RUNTIME/lease.json" --frame <FRAME> --x 540 --y 1200 \
  --observe-after --json

cordgeist --runtime "$RUNTIME" swipe \
  --lease-file "$RUNTIME/lease.json" --frame <FRAME> \
  --from 540,1800 --to 540,600 --duration-ms 300

echo "secret text" | cordgeist --runtime "$RUNTIME" type \
  --lease-file "$RUNTIME/lease.json" --frame <FRAME> --stdin

cordgeist --runtime "$RUNTIME" key \
  --lease-file "$RUNTIME/lease.json" --frame <FRAME> --key enter
```

`--key` accepts `enter`, `tab`, `escape`, `backspace` (HID usages). Anything
else returns `unsupported-key`. Note: `key` currently runs only on the
labeled software backend — native AOA key delivery is not wired [measured].
Android navigation (Back/Home/Recents) is not a HID key.

If a command exits 3, resolve the true outcome before retrying:

```sh
cordgeist --runtime "$RUNTIME" action status \
  --lease-file "$RUNTIME/lease.json" --seq <SEQ> --json
```

Always release when done:

```sh
cordgeist --runtime "$RUNTIME" release --lease-file "$RUNTIME/lease.json"
cordgeist --runtime "$RUNTIME" daemon stop     # when finished entirely
```

## Remote mode (agent has no local access to the host)

On the host:

```sh
CORDGEIST_RELAY_TOKEN='<agent token>' cordgeist remote \
  --relay https://<relay-host> --token-file "$RUNTIME/remote-token"
```

Or expose `cordgeist mcp remote` via cloudflared / Tailscale Funnel — see
docs/tunnel.md. The remote agent then speaks MCP streamable HTTP to the
public URL with `Authorization: Bearer <client token>`; it never needs shell
access to the phone host.
