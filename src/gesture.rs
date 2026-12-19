//! Bounded single-contact HID-space plans. No inferred calibration or payload logs.
use crate::{api::ErrorCode, session_input::Transition};
use std::time::Duration;
#[derive(Clone)]
pub enum Gesture {
    Tap {
        at: (u16, u16),
        duration: Duration,
    },
    Hold {
        at: (u16, u16),
        duration: Duration,
    },
    Swipe {
        from: (u16, u16),
        to: (u16, u16),
        duration: Duration,
    },
    /// Long-press then move: the contact dwells at `from` for `dwell` before
    /// travelling to `to` over `duration`. Single contact only.
    Drag {
        from: (u16, u16),
        to: (u16, u16),
        dwell: Duration,
        duration: Duration,
    },
    /// Two short contacts at the same point separated by `gap`.
    DoubleTap {
        at: (u16, u16),
        tap: Duration,
        gap: Duration,
    },
}
fn bounded(d: Duration, min_ms: u64, max_ms: u64) -> bool {
    d >= Duration::from_millis(min_ms)
        && d <= Duration::from_millis(max_ms)
        && d.as_nanos().is_multiple_of(1_000_000)
}
fn contact(down: bool, at: (u16, u16)) -> Transition {
    Transition::Contact {
        down,
        x: at.0,
        y: at.1,
    }
}
impl Gesture {
    pub fn plan(&self) -> Result<Vec<(Duration, Transition)>, ErrorCode> {
        match *self {
            Self::Tap { at, duration } | Self::Hold { at, duration }
                if bounded(duration, 20, 10_000) =>
            {
                Ok(Self::line(at, at, Duration::ZERO, duration, 1))
            }
            Self::Swipe { from, to, duration }
            | Self::Drag {
                from,
                to,
                duration,
                dwell: Duration::ZERO,
            } if bounded(duration, 20, 10_000) => {
                Ok(Self::line(from, to, Duration::ZERO, duration, 16))
            }
            Self::Drag {
                from,
                to,
                dwell,
                duration,
            } if bounded(dwell, 1, 5_000)
                && bounded(duration, 20, 10_000)
                && dwell + duration <= Duration::from_secs(10) =>
            {
                Ok(Self::line(from, to, dwell, duration, 16))
            }
            Self::DoubleTap { at, tap, gap }
                if bounded(tap, 10, 1_000) && bounded(gap, 0, 2_000) =>
            {
                Ok(vec![
                    (Duration::ZERO, contact(true, at)),
                    (tap, contact(false, at)),
                    (tap + gap, contact(true, at)),
                    (tap + tap + gap, contact(false, at)),
                ])
            }
            _ => Err(ErrorCode::InvalidRequest),
        }
    }
    /// One held contact travelling from `from` to `to`: down at t=0, stills at
    /// `from` until `offset`, then interpolates to `to` over `duration`.
    fn line(
        from: (u16, u16),
        to: (u16, u16),
        offset: Duration,
        duration: Duration,
        segments: u32,
    ) -> Vec<(Duration, Transition)> {
        let mut plan = Vec::with_capacity(segments as usize + 2);
        plan.push((Duration::ZERO, contact(true, from)));
        if segments > 1 {
            for index in 1..=segments {
                let interpolate = |a: u16, b: u16| -> u16 {
                    ((i64::from(a) * (i64::from(segments - index))
                        + i64::from(b) * i64::from(index)
                        + i64::from(segments) / 2)
                        / i64::from(segments)) as u16
                };
                plan.push((
                    offset + duration * index / segments,
                    contact(true, (interpolate(from.0, to.0), interpolate(from.1, to.1))),
                ));
            }
        }
        plan.push((offset + duration, contact(false, to)));
        plan
    }
}
