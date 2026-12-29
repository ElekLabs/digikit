//! [`StockCall`]: the call into the firmware that sets one knob, as a received CC does, and the count of calls in flight. The function may wait for a lock, so this code
//! can be on the stack of the MIDI task while the UI task runs: the service refuses to be taken down while the count is not 0.
use crate::mappings::{Mappings, ANY_MACHINE};
use crate::route::{route, Turn};
use core::sync::atomic::{AtomicU32, Ordering};
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;

/// The tracks of the device `id` that may be written. One copy for the two callers.
#[inline(never)]
pub fn limits(id: u32) -> Option<&'static TrackLimits> {
    TrackLimits::of(id)
}

/// Whether `track` may be written at all: a track with a sound, or the FX track. The one check of a track's number, before any call into the firmware.
#[inline(always)]
pub fn writable(limits: &TrackLimits, track: u32) -> bool {
    Set::Sound.admits(limits, track) || Set::Fx.admits(limits, track)
}

/// The parameter set of a code and track, by the function it sets a knob with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    Sound,
    Fx,
}

impl Set {
    /// Whether `track` of a device is one this set may be called for.
    #[inline(always)]
    pub fn admits(self, limits: &TrackLimits, track: u32) -> bool {
        match self {
            Set::Sound => track < limits.sound_tracks,
            Set::Fx => limits.fx_track == Some(track),
        }
    }
}

/// The firmware's part of the call. Every function may be called from the MIDI task.
pub trait Firmware {
    /// The machine type of `track`; negative for none.
    fn machine_of(&self, track: u32) -> i32;
    /// The parameter object of `code` on `track` and its set. `E_SET_NO_PROJECT` before there is a project; `E_UNMAPPABLE` when the set is neither (a Trig or MIDI
    /// knob).
    fn parameter_set(&self, code: u32, track: u32) -> Result<(usize, Set), Status>;
    /// Set the knob, with the lock of the step in live recording; nothing is sent.
    fn receive(&self, set: Set, object: usize, code: u32, raw: i32, track: u32);
}

/// The calls in flight.
#[derive(Default)]
pub struct StockCall {
    in_flight: AtomicU32,
}

impl StockCall {
    pub const fn new() -> StockCall {
        StockCall {
            in_flight: AtomicU32::new(0),
        }
    }

    #[inline(always)]
    pub fn busy(&self) -> bool {
        self.in_flight.load(Ordering::Acquire) != 0
    }

    /// A call begins. There is one writer of the count, the MIDI task, so a load and a store do (the ColdFire has no atomic add).
    #[inline(always)]
    pub fn begin(&self) {
        let count = self.in_flight.load(Ordering::Relaxed);
        self.in_flight.store(count + 1, Ordering::SeqCst);
    }

    /// A call ended.
    #[inline(always)]
    pub fn end(&self) {
        let count = self.in_flight.load(Ordering::Relaxed);
        self.in_flight.store(count - 1, Ordering::SeqCst);
    }

    /// Carry out one control change (status byte, number, value): every live mapping of its channel and number, counted as in flight from before the first call to
    /// after the last; false when none set a knob. Nothing that may block runs before the count is up or after it is down.
    #[inline]
    pub fn run(
        &self,
        mappings: &Mappings,
        message: [u8; 3],
        firmware: &impl Firmware,
        limits: &TrackLimits,
    ) -> bool {
        // no mapping: the message leaves at once
        let Some((mut slot, mut turn)) = route(mappings, 0, message) else {
            return false;
        };
        self.begin();
        let mut taken = false;
        loop {
            taken |= deliver(firmware, limits, &turn);
            match route(mappings, slot + 1, message) {
                Some(next) => (slot, turn) = next,
                None => break,
            }
        }
        self.end();
        taken
    }
}

/// Set one knob; false when the track has another machine, or the set is not one for the track: then nothing is called that writes.
pub fn deliver(firmware: &impl Firmware, limits: &TrackLimits, turn: &Turn) -> bool {
    if turn.machine != ANY_MACHINE && firmware.machine_of(turn.track) != i32::from(turn.machine) {
        return false;
    }
    let Ok((object, set)) = firmware.parameter_set(turn.code, turn.track) else {
        return false;
    };
    if !set.admits(limits, turn.track) {
        return false;
    }
    firmware.receive(set, object, turn.code, turn.raw, turn.track);
    true
}

#[cfg(test)]
mod tests;
