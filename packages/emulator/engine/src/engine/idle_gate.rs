//! The idle gate: when a free-running guest has nothing to do, the host stops stepping it until something asks for it.
//!
//! Idle is a stretch of emulated time, after boot, in which the transport is stopped, the output is silent, no input is waiting or held
//! and the ColdFire is mostly in its idle loop (the firmware is not loading, saving or importing). The gate sees those signals once per
//! chunk (`observe`) and the wake-ups (`restart`); `Engine::wants_chunk` reads `asleep` next to the run mode, so a sleeping guest and a
//! paused one stop the same way. Emulated time stands still while it sleeps.

/// A peak at or below this is silence: -120 dBFS on a full scale of 1.0.
pub const SILENCE_PEAK: f32 = 1.0e-6;

/// The ColdFire is busy when, over a window of this many emulated seconds, less than [`IDLE_SHARE_MIN`] of its instructions are idle-loop
/// replays. At rest the firmware's own housekeeping shows a share of 0.40 to 0.47 on the two firmwares; a project load or save, which
/// stays silent, shows at most 0.15, mostly 0 (finding 147).
pub const BUSY_WINDOW_S: f64 = 0.1;

/// The idle-loop share of the ColdFire instructions below which a window is busy: between the busiest window of a save or load (0.15) and the quietest at rest (0.40).
pub const IDLE_SHARE_MIN: f64 = 0.25;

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
    /// A panel button is down, pressed and not yet released: a long press or a hold-to-confirm is timing.
    pub input_held: bool,
    /// ColdFire instructions the chunk ran (interpreted and skipped), and how many of them the idle loop replayed.
    pub cf_instructions: u64,
    pub cf_idle_instructions: u64,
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
    /// The ColdFire instructions of the window being filled, and its length.
    window_s: f64,
    window_instructions: u64,
    window_idle: u64,
}

impl Default for IdleGate {
    fn default() -> Self {
        Self {
            enabled: false,
            hold_s: DEFAULT_HOLD_S,
            quiet_s: 0.0,
            asleep: false,
            window_s: 0.0,
            window_instructions: 0,
            window_idle: 0,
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
        self.start_over();
        std::mem::take(&mut self.asleep).then_some(Change::Woke)
    }

    fn start_over(&mut self) {
        self.quiet_s = 0.0;
        self.window_s = 0.0;
        self.window_instructions = 0;
        self.window_idle = 0;
    }

    /// Feed one chunk. Quiet time adds up while every signal is quiet and starts over at any activity, and at a busy ColdFire window
    /// (the idle share is judged per [`BUSY_WINDOW_S`], so work at the end of a long quiet stretch is seen); a chunk with no audio adds
    /// nothing, so a guest without audio never sleeps.
    pub fn observe(&mut self, window: Window) -> Option<Change> {
        if !self.enabled || self.asleep {
            return None;
        }
        if !window.booted
            || window.transport_active
            || window.input_pending
            || window.input_held
            || window.peak > SILENCE_PEAK
        {
            self.start_over();
            return None;
        }
        self.window_s += window.seconds;
        self.window_instructions += window.cf_instructions;
        self.window_idle += window.cf_idle_instructions;
        if self.window_s >= BUSY_WINDOW_S {
            let busy = (self.window_idle as f64) < IDLE_SHARE_MIN * self.window_instructions as f64;
            if busy {
                self.start_over();
                return None;
            }
            self.window_s = 0.0;
            self.window_instructions = 0;
            self.window_idle = 0;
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
