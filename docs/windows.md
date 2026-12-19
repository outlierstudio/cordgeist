# Windows host support — scaffold notes

Status: **experimental, deferred**. Nothing here compiles for Windows today;
this document records the port plan so a spike can pick it up.

## IPC: named pipes replace Unix sockets

`src/ipc` is `cfg(target_family = "unix")` — a Windows build has no `ipc`
module at all. The Windows port needs an equivalent `Endpoint` on named pipes:

- Endpoint name: `\\.\pipe\cordgeist-<digest>` where `<digest>` is a keyed hash
  of the runtime dir path (the Unix socket path equivalent — per-runtime,
  not enumerable by other users' processes guessing a fixed name).
- Server ACL: restrict to the current user SID (`O:S-1-5-21-...` SDDL via
  `windows-sys` `Win32_Security`), mirroring the `0700` directory rule.
- Dependencies needed: `windows-sys` (`Win32_System_Pipes`,
  `Win32_Foundation`, `Win32_Security`, `Win32_Storage_FileSystem` for
  `WaitNamedPipe`/`CreateFile`). None are in Cargo.toml yet.
- The lock-file singleton (`instance.lock`) maps to
  `CreateFile` with exclusive share mode, or a named mutex.
- `fd_path`/`/proc/self/fd` have no analog: pipe cleanup is process-lifetime,
  so the Drop-side inode check becomes "server owns the pipe instance".

## Input: WinUSB constraint

libusb on Windows needs a WinUSB-bound driver. On Samsung devices that meant a
whole-device Zadig driver swap [measured: vendor PORTING.md], which violates
"no driver changes" (AGENTS.md). The remaining reachable set is phones whose
stock driver is already WinUSB — Google's USB Driver, i.e. Pixels [inferred].

Fallbacks worth spiking before writing code:

1. `aoahid_adb_proxy`-style transport over `adb forward` — keeps the stock
   driver, adds latency; whether libaoahid supports it is open.
2. Bluetooth HID backend (docs/bluetooth.md) — the same scaffold works on
   Windows via `Windows.Devices.Bluetooth` instead of BlueZ [guess].

## Decision gate

Until a Windows box + Pixel are available, the honest claim is: daemon, CLI,
relay and dialer are portable-POSIX code; Windows is a named-pipe +
WinUSB-driver port that has not started.
