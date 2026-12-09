//! The idle gate: when a free-running guest has nothing to do, the host stops stepping it until something asks for it.
//!
//! Idle is a stretch of emulated time, after boot, in which the transport is stopped, the output is silent and no input is waiting. The gate sees
//! those three signals once per chunk (`observe`) and the wake-ups (`wake`); `Engine::wants_chunk` reads `asleep` next to the run
//! mode, so a sleeping guest and a paused one stop the same way. Emulated time stands still while it sleeps.

/// A peak at or below this is silence: -120 dBFS on a full scale of 1.0.
pub const SILENCE_PEAK: f32 = 1.0e-6;

/// The default hold: emulated seconds of quiet before the gate sleeps.
pub const DEFAULT_HOLD_S: f64 = 2.0;

/// What one chunk showed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// The firmware has reached its main panel (before that it is booting, not idle).
    pub booted: bool,
    /// Emulated seconds of output audio the chunk produced.
    pub seconds: f64,
    /// The largest absolute sample of that audio.
    pub peak: f32,
    /// The sequencer is playing (or stopping): the firmware's transport words are not both zero.
    pub transport_active: bool,
    /// An input (key, encoder) is scheduled and not yet delivered.
    pub input_pending: bool,
}

/// A change of the gate's state, for the event and the status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Slept,
    Woke,
}

#[derive(Debug)]
pub struct IdleGate {
    enabled: bool,
    hold_s: f64,
    quiet_s: f64,
    asleep: bool,
}

impl Default for IdleGate {
    fn default() -> Self {
        Self {
            enabled: false,
            hold_s: DEFAULT_HOLD_S,
            quiet_s: 0.0,
            asleep: false,
        }
    }
}

impl IdleGate {
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn hold_s(&self) -> f64 {
        self.hold_s
    }

    pub fn asleep(&self) -> bool {
        self.asleep
    }

    /// Switch the gate on or off and set its hold (emulated seconds). The hold starts over; turning it off wakes the guest.
    pub fn configure(&mut self, enabled: bool, hold_s: Option<f64>) -> Option<Change> {
        self.enabled = enabled;
        if let Some(hold_s) = hold_s {
            self.hold_s = hold_s.max(0.0);
        }
        self.restart()
    }

    /// Something asked for the guest (a request, an input, a new runtime, the end of a user pause): wake, and hold again.
    pub fn restart(&mut self) -> Option<Change> {
        self.quiet_s = 0.0;
        std::mem::take(&mut self.asleep).then_some(Change::Woke)
    }

    /// Feed one chunk. Quiet time adds up while all three signals are quiet and starts over at any activity; a chunk with no
    /// audio adds nothing, so a guest without audio never sleeps.
    pub fn observe(&mut self, window: Window) -> Option<Change> {
        if !self.enabled || self.asleep {
            return None;
        }
        if !window.booted
            || window.transport_active
            || window.input_pending
            || window.peak > SILENCE_PEAK
        {
            self.quiet_s = 0.0;
            return None;
        }
        self.quiet_s += window.seconds;
        if self.quiet_s >= self.hold_s && self.quiet_s > 0.0 {
            self.asleep = true;
            return Some(Change::Slept);
        }
        None
    }
}

#[cfg(test)]
mod tests;
