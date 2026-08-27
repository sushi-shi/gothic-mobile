//! `com.nokia.mid.ui.DeviceControl` — the Nokia device-capability surface. The
//! game uses only vibration: `DeviceControl.startVibra(50, 500L)` (and one
//! `1000L`) on hits/events, plus the implicit `stopVibra`.
//!
//! **R9: a host capability, modelled as STATE + emitted operations, never a
//! real device poke.** Like [`crate::media`], this records what the host is
//! asked to do into a single ordered op sink (R4) — the host (evdev on desktop,
//! `navigator.vibrate` on web) renders it, or honestly no-ops. A test asserts
//! the op sequence, not a buzz.
//!
//! Nokia signature (R10): `startVibra(int freq, int duration)` — `freq` is the
//! intensity as a percentage `0..=100`, `duration` is milliseconds. Out-of-range
//! arguments are rejected rather than sent to the host as nonsense.

use gothic_jvm::JavaError;

/// The maximum vibration intensity percentage Nokia accepts.
pub const MAX_VIBRA_FREQ: i32 = 100;

/// One operation the vibration model asks the host to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostDeviceOp {
    /// `startVibra(freq, duration)` — buzz at `freq`% for `duration_ms`.
    StartVibra { freq: i32, duration_ms: i32 },
    /// `stopVibra()` — halt any ongoing vibration.
    StopVibra,
}

/// `com.nokia.mid.ui.DeviceControl` as runtime state: the single ordered
/// host-op sink (R4). Held by the game shell like the other device surfaces.
#[derive(Debug, Default)]
pub struct DeviceControl {
    ops: Vec<HostDeviceOp>,
    vibrating: bool,
}

impl DeviceControl {
    pub fn new() -> Self {
        Self::default()
    }

    /// The ops emitted so far, in order.
    pub fn ops(&self) -> &[HostDeviceOp] {
        &self.ops
    }

    /// Take (and clear) the emitted ops — e.g. between test phases.
    pub fn drain_ops(&mut self) -> Vec<HostDeviceOp> {
        std::mem::take(&mut self.ops)
    }

    /// Whether a vibration is currently requested (for host/test state checks).
    pub fn is_vibrating(&self) -> bool {
        self.vibrating
    }

    /// `startVibra(int freq, int duration)`. `freq` is intensity `0..=100`,
    /// `duration_ms` milliseconds. Rejects out-of-range arguments (R10) instead
    /// of forwarding garbage to the host. A `freq` of `0` (silence) is legal per
    /// Nokia and simply asks for no intensity.
    pub fn start_vibra(&mut self, freq: i32, duration_ms: i32) -> Result<(), JavaError> {
        if !(0..=MAX_VIBRA_FREQ).contains(&freq) {
            return Err(JavaError::IllegalArgument("startVibra freq out of 0..=100"));
        }
        if duration_ms < 0 {
            return Err(JavaError::IllegalArgument("startVibra duration negative"));
        }
        self.vibrating = freq > 0 && duration_ms > 0;
        self.ops
            .push(HostDeviceOp::StartVibra { freq, duration_ms });
        Ok(())
    }

    /// `stopVibra()` — halt vibration.
    pub fn stop_vibra(&mut self) {
        self.vibrating = false;
        self.ops.push(HostDeviceOp::StopVibra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_vibra_emits_the_games_request() {
        // The exact call the game makes on a hit: startVibra(50, 500L).
        let mut d = DeviceControl::new();
        d.start_vibra(50, 500).unwrap();
        assert_eq!(
            d.ops(),
            &[HostDeviceOp::StartVibra {
                freq: 50,
                duration_ms: 500
            }]
        );
        assert!(d.is_vibrating());
    }

    #[test]
    fn stop_vibra_emits_and_clears() {
        let mut d = DeviceControl::new();
        d.start_vibra(50, 1000).unwrap();
        d.stop_vibra();
        assert!(!d.is_vibrating());
        assert_eq!(
            d.drain_ops(),
            vec![
                HostDeviceOp::StartVibra {
                    freq: 50,
                    duration_ms: 1000
                },
                HostDeviceOp::StopVibra,
            ]
        );
    }

    #[test]
    fn out_of_range_arguments_are_rejected() {
        // R3 can-fail controls: bad freq/duration never reach the host.
        let mut d = DeviceControl::new();
        assert!(d.start_vibra(101, 500).is_err());
        assert!(d.start_vibra(-1, 500).is_err());
        assert!(d.start_vibra(50, -1).is_err());
        assert!(d.ops().is_empty());
        // Boundary values are accepted.
        assert!(d.start_vibra(0, 0).is_ok());
        assert!(d.start_vibra(100, 1).is_ok());
    }
}
