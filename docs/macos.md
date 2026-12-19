# macOS host support

Status: **experimental, compile-unverified**. The code is portable Unix; no
Mac or phone has run it. Everything below is labeled by evidence.

## What was ported

The daemon, IPC, MCP adapter, relay dialer, and all CLI commands were gated on
`cfg(target_os = "linux")`. The gates are now `cfg(target_family = "unix")`
for the portable modules (`ipc`, `pairing_store`, `discovery_service`, `mcp`,
`remote`), and the two Linux-only APIs inside `src/ipc/endpoint.rs` are ported:

- `socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0)` — the flag
  bits in the type field are Linux-only. On macOS the socket is created plain
  and `fcntl(F_SETFD FD_CLOEXEC)` / `fcntl(F_SETFL O_NONBLOCK)` set the same
  flags. [inferred: standard POSIX, compile-unverified]
- `/proc/self/fd/<fd>` — no procfs on macOS. `fd_path()` resolves the open
  directory fd with `fcntl(F_GETPATH)` instead. [inferred: F_GETPATH returns
  the directory's absolute path, compile-unverified]

Every other `libc` call in the ported surface (`openat`, `mkdirat`,
`renameat`, `unlinkat`, `O_DIRECTORY`, `O_NOFOLLOW`, `poll`, `waitpid`,
`geteuid`, `setsid`, `process_group`, `dlsym`) is POSIX and available on
macOS. [measured by inspection of each call site]

## What is not ported

- `native-aoa` (AOA HID input) stays Linux-gated everywhere it appears:
  `all(target_os = "linux", feature = "native-aoa")`. The vendored libaoahid
  builds on macOS per its PORTING.md but never ran against a phone there
  [measured: vendor doc]. Until the spike below happens, a macOS build is
  software-fake/observation-only.
- No build script fetches dependencies; the macOS libaoahid build needs the
  same `AOAHID_LIB_DIR` convention on a real Mac.

## Required spike before claiming macOS input

1. On a real Mac with a real phone: can libaoahid claim the AOA interface
   while the adb server holds the ADB interface? On Linux the two coexist;
   on macOS this is unknown [guess]. Use libaoahid's `aoahid_adb_proxy`
   mechanism — never kill the adb server (AGENTS.md rule).
2. `cargo check --target aarch64-apple-darwin` cannot run from a Linux host
   (blake3 and aws-lc-sys build scripts need a Darwin toolchain) — the port
   is verified only by inspection until a Mac compiles it [measured].
3. Notarization needs a paid Apple developer account, which breaks the ~$5
   budget. Ship ad-hoc signed (`codesign -s -`) and document
   `xattr -d com.apple.quarantine` for local builds [inferred].

## Verify on a Mac

```sh
source scripts/env.sh
cargo build --locked --features fake
./scripts/check.sh
cordgeist --runtime "$RUNTIME" doctor
```

`doctor`'s libusb check uses `dlsym(RTLD_DEFAULT, "libusb_get_version")`
which works on macOS when libusb is linked (e.g. `brew install libusb`).
