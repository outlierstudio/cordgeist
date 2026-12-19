# Bluetooth HID input — experimental scaffold

Status: **scaffold only**. `src/bluetooth.rs` (feature `bluetooth-hid`)
provides `BluetoothHid`, an `InputBackend` whose `execute` always returns
`InputStatus::NotSent` and `Cleanup::Neutral`. It exists so a real transport
can land behind the existing backend seam without touching fencing, leases,
or receipts [measured: `src/backend.rs` trait].

## Why Bluetooth HID at all

AOA requires USB. Bluetooth HID removes the cable: the host advertises as an
HID digitizer, the phone pairs and treats it as a touch device. Open questions
(spike before building):

1. Does Android accept a Bluetooth **digitizer** (absolute touch) report
   descriptor? Ghosthand's own research left this untested [inferred]. The
   fallback descriptor is an absolute mouse — hover + click, no multi-touch.
2. The screen still needs a channel: wireless ADB (Android 11+ wireless
   debugging) or the relay path. Bluetooth alone gives input, not observation.
3. Linux needs BlueZ with `bluetoothd`'s input plugin disabled and root, per
   phoneuse's documentation [measured: their doc]. Root conflicts with the
   daemon's current unprivileged model — likely a separate helper process.
4. BlueZ pairing/L2CAP HID control+interrupt channels: which profile
   (HoGP vs raw HID SDP record) does Android accept?

## Safety posture

When a real transport lands it must keep every existing guarantee: bounded
operations, neutralization on fence, uncertain receipts on lost reply, and no
input before explicit verification. The stub deliberately sends nothing —
shipping a stub that returns `Sent` would be false evidence.
