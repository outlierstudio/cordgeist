# Validation and release gates

Software/fake tests prove invariants only. Loopback relay tests prove local
process plumbing only. Neither is phone evidence.

## Pre-hardware candidate gate

Run these exact local gates from the release-candidate commit:

```sh
CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=4 ./scripts/check.sh
./scripts/build-native.sh
./scripts/check-native.sh
cargo test --locked --features bluetooth-hid --lib bluetooth
./scripts/validate-candidate.sh build/releases/<exact-source-commit>/cordgeist-v2.0.0-linux-x86_64.tar.gz
```

A candidate pass means archive structure, source identity, checksums, extracted
loader behavior, docs inclusion, glibc-ceiling classification, and no-fake-native-library
checks passed. It
does not mean touch delivery, coordinate calibration, OCR accuracy, multi-phone
safety, deployed relay behavior, or release approval.

## Phone checks

Use an isolated private runtime, one authorized unlocked
test phone, the extracted binary and synthetic data. Follow the [CLI workflow](cli.md)
for command arguments. Keep the same runtime across clients. Stop immediately on
a wrong target, unexplained effect or uncertain cleanup. Never retry an unknown
action under a new sequence.

1. **P2 discovery first.** Run `daemon start`, `list`, `doctor` and `status`.
   Check unauthorized, offline, missing permission, ambiguous or blank identity
   and reconnection on the same and different ports. Check exact transport,
   active user, viewport, rotation and fresh PNG dimensions on the device.
   Require refusal wherever identity or geometry cannot be established.
2. **G1 controlled USB input.** Use `setup test-area`, then `setup calibrate`.
   Open the owned target page as described in the CLI guide. Only run
   `setup calibrate --probe` with the first target intact. Verify all three
   effects and neutralization. With verified mapping, complete at least 100
   tap/capture cycles, 20 swipes, 10 holds and the supported US ANSI corpus
   via stdin. Check focus, modifiers, Enter, app intents, drag and double tap.
   Observe effects while ADB capture continues. Check for missed or stuck
   controls, registration delay and unchanged USB configuration.
3. **G2 measured mapping.** Check target centers and edges at every claimed
   orientation, resolution override and screenshot scale. Reopen the saved
   profile. Change rotation or attachment with work queued. Require zero effects
   from stale frames, leases and generations. Refuse unsupported layouts.
4. **P11 recovery.** Contend with CLI and official MCP, then an actual agent.
   Exercise expiry, revoke and cancellation during each gesture, duplicate
   requests, reply loss, disconnect and restart. On the isolated test daemon
   exercise SIGTERM and SIGKILL during held input. Check the actual phone for
   stuck controls before resuming. Unplug during swipe, capture and transfer.
   Test sleep, wake, reboot, changed keyboard layout, secure screens and
   unavailable UI/OCR. Confirm fresh observation, no replay and truthful
   partial outcomes. Measure OCR accuracy separately if advertised.
5. **G4 media.** Verify synthetic bytes and MediaStore name, MIME and size,
   then observe the target picker. Test low storage, interrupted transfer,
   unavailable scanner and user change. Keep indexing unknown without row
   evidence. Verify an actual Bot-to-host handoff before claiming that workflow.
6. **Remote acceptance.** On an explicitly approved TLS deployment check
   authentication, role separation, revocation, timeout and disconnect. Exercise
   remote login, image blocks, control and the intended demonstration.
7. **G3 before Pro.** Run independent clients on two phones under concurrent
   screenshots and a large transfer. Reconnect each separately. Verify that
   no input crosses devices and contention on one leaves the other usable.

After each run release leases, stop the test daemon and test-area process,
restore changed display/layout settings and remove synthetic media and private
captures. Confirm the device is neutral and the original ADB setup still works.
For each case record the commit, artifact checksum, host/Android builds,
backend, anonymous device label, setup, attempts, observed outcomes, sanitized
receipt states, failures and restoration in a private test report. Exclude phone
content, serials, typed data and credentials. After warmup, collect at least
30 monotonic samples per latency case for discovery, capture/decode/resize,
input, post-action capture, OCR, transfer and dual-phone load. Record p50/p95,
throughput, CPU and memory. Limit compatibility claims to measured combinations.
