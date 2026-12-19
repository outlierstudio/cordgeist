<div align="center">
<h1>Cordgeist v2</h1>
<p>Give AI agents real hands on an Android phone over USB.</p>
<a href="LICENSE"><img src="https://img.shields.io/github/license/outlierstudio/cordgeist" alt="MIT license"></a>
<a href="https://github.com/outlierstudio/cordgeist"><img src="https://img.shields.io/github/stars/outlierstudio/cordgeist" alt="GitHub stars"></a>
</div>

Cordgeist lets agents control an Android phone through a Linux CLI or MCP client. Android sees a USB touchscreen and keyboard. ADB supplies screenshots, UI elements, app controls and file transfer. No root or phone app is required.

## What’s new in v2

- Use an element reference or screen coordinates to tap, hold, double-tap, swipe or drag.
- Find visible text with optional local Tesseract OCR. Capture the screen when an app exposes no accessible controls.
- Launch apps by name, open HTTP and HTTPS links, inspect the foreground app and batch commands.
- Select an exact phone when several are connected. The daemon manages one exclusive lease per phone.
- Use [local MCP](docs/mcp.md), the [shell skill](skills/cordgeist-shell/SKILL.md) or the [remote connection guide](docs/remote.md).

## Install

Build on Linux x86_64 with Rust 1.97.1, CMake ≥3.20, a C++20 compiler, Ninja, pkg-config and matching libusb headers and runtime ≥1.0.30. Install Google platform-tools separately and put `adb` on PATH.

```sh
git clone https://github.com/outlierstudio/cordgeist.git
cd cordgeist
cargo fetch --locked --target x86_64-unknown-linux-gnu
./scripts/build-native.sh
AOAHID_LIB_DIR="$PWD/build/native-prefix/lib" cargo build --offline --release --locked --features native-aoa
export PATH="$PWD/target/release:$PATH"
```

This build uses the host's libc; it is not a portable binary promise. See [dependencies](docs/dependencies.md) and [portable build requirements](packaging/PORTABLE-BUILD.md).
For USB permission errors, review and explicitly install the scoped [udev rule](packaging/UDEV.md). Its normal-mode ID covers the tested Samsung; other IDs need a local rule. No silent sudo or driver changes.

## Quickstart

Connect your unlocked phone by USB, enable USB debugging and approve the host key. Close older Cordgeist MCP sessions before switching versions.

```sh
RUNTIME="$HOME/.local/state/cordgeist"
install -d -m 700 "$RUNTIME"
export CORDGEIST_ADB="$(command -v adb)"
cordgeist --runtime "$RUNTIME" setup
cordgeist --runtime "$RUNTIME" doctor --json
```

If setup requests calibration, follow the [Linux setup guide](docs/setup-linux.md) and [CLI workflow](docs/cli.md). Only run the probe with the first target untouched on the Cordgeist test page.

## Use it with an agent

Run setup first. Use `command -v cordgeist` to locate the executable; replace both absolute paths below with it and the runtime created in Quickstart. JSON/TOML examples do not expand `$HOME`. Use one client at a time and close stale MCP connections.

### Cursor

Merge into `.cursor/mcp.json` or `~/.cursor/mcp.json` ([format](https://cursor.com/docs/mcp)):
```json
{"mcpServers":{"cordgeist":{"type":"stdio","command":"/absolute/path/cordgeist/target/release/cordgeist","args":["--runtime","/absolute/path/cordgeist-runtime","mcp"]}}}
```

### Claude Code

Merge into the project's `.mcp.json` ([format](https://code.claude.com/docs/en/mcp)) and approve the server when prompted:
```json
{"mcpServers":{"cordgeist":{"type":"stdio","command":"/absolute/path/cordgeist/target/release/cordgeist","args":["--runtime","/absolute/path/cordgeist-runtime","mcp"]}}}
```

### Codex

Add to `~/.codex/config.toml` ([format](https://developers.openai.com/codex/mcp/)):
```toml
[mcp_servers.cordgeist]
command = "/absolute/path/cordgeist/target/release/cordgeist"
args = ["--runtime", "/absolute/path/cordgeist-runtime", "mcp"]
```

### Try a read-only task

Run `cordgeist --runtime "$RUNTIME" doctor --json`, then open a fresh agent chat:
> Open Settings, search for 'Bluetooth', and tell me whether it's on. Do not toggle Bluetooth. Finish with session_finish.

Prefer listing elements → passing `item.element` to the click tool → listing again. Use a screenshot when needed. If a client says unavailable, check its executable and runtime paths, including any stale global MCP entry. [MCP details](docs/mcp.md).

## Using the phone

Start with a harmless task such as asking the agent to open Settings, read the Bluetooth state without changing it, and finish the session.

Use `mobile_list_elements_on_screen` before a tap and again after the screen changes. Pass the element reference directly to the click tool. Mobile coordinates use screen pixels. Legacy tools use the frame and pixel dimensions of the returned screenshot.

Typing uses a US-ANSI keyboard layout. Confirm focus first. A `sent` receipt means the HID reports were delivered. Long text can still be arriving, so check the field before submitting. ENTER uses HID. BACK and HOME are unavailable. For secrets use the CLI’s stdin option. Screenshots and UI labels requested over MCP can reach the chosen model provider.

## Safety

- **One authority:** daemon-owned selection, isolated session leases, exact routing and execution-time fencing; no credential handling by the model.
- **No blind retry:** uncertain mutations retain their original identity; resolve status instead of repeating potentially delivered input.
- **Bounded cleanup and observation:** coordinate/frame checks, cancellation and neutralization remain mandatory; UI text is untrusted, editable values withheld, and screenshots are not silently saved.

## Contributing

Use the pinned toolchain and cached dependencies. Run `./scripts/check.sh`, `./scripts/build-native.sh`, then `./scripts/check-native.sh`; keep software/fake results separate from hardware evidence. See [API](docs/api.md) and [CLI](docs/cli.md).

## License

[MIT](LICENSE). Preserve [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md). Pinned libaoahid is MIT; mobile-mcp adaptations are Apache-2.0. Bundled libusb is LGPL-2.1-or-later and requires its notices, corresponding source and replaceable shared-library obligations; see [portable packaging](packaging/PORTABLE-BUILD.md).
