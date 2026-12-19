//! Experimental Bluetooth HID input backend — scaffold only.
//!
//! Every input reports `NotSent`: nothing is paired, connected, or claimed.
//! The seam exists so the daemon can later select Bluetooth as an
//! `InputBackend` without touching the actor, fencing, or receipt layers.
//! Requirements and open questions are documented in docs/bluetooth.md.
use crate::api::{Cleanup, InputStatus};
use crate::backend::{Cancel, InputBackend, InputOutcome, PreparedInput};

/// Labeled experimental backend: until the BlueZ spike lands a real
/// transport, every call fails closed with `NotSent` and `Neutral` cleanup.
pub struct BluetoothHid {
    /// Host Bluetooth adapter address is owned by the future pairing flow;
    /// retained here so the shape of the backend is reviewable.
    _private: (),
}

impl BluetoothHid {
    /// Construction is explicit; nothing scans, pairs, or opens a channel.
    pub fn new() -> Self {
        Self { _private: () }
    }
}

impl Default for BluetoothHid {
    fn default() -> Self {
        Self::new()
    }
}

impl InputBackend for BluetoothHid {
    fn label(&self) -> &'static str {
        "bluetooth-hid-experimental"
    }
    fn execute(&mut self, _: PreparedInput, _: u64, _: &Cancel) -> InputOutcome {
        InputOutcome {
            status: InputStatus::NotSent,
            cleanup: Cleanup::Neutral,
        }
    }
    fn neutralize(&mut self, _: u64) -> Cleanup {
        Cleanup::Neutral
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experimental_backend_never_sends() {
        let mut backend = BluetoothHid::new();
        assert_eq!(backend.label(), "bluetooth-hid-experimental");
        let outcome = backend.execute(PreparedInput::Tap(1, 1), 1000, &Cancel::default());
        assert!(matches!(outcome.status, InputStatus::NotSent));
        assert!(matches!(outcome.cleanup, Cleanup::Neutral));
        assert!(matches!(backend.neutralize(1000), Cleanup::Neutral));
    }
}
