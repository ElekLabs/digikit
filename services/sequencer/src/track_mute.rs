//! `TrackMute`: which tracks have their audio trigs suppressed. A pure mask: what a muted call does is the owner's (`Sequencer::decide`).
//!
//! Prototype scaffolding of the relay proof (mute and solo are module policy; the service will offer a trig callback chain instead). It will be replaced.

/// The tracks the mask covers (a pattern has 16).
pub const TRACKS: u32 = 16;

use dkrt_abi::provider::Status;
use dkrt_sdk::E_RANGE;

/// A mute mask: bit `t` set means track `t` is muted. A track outside the mask is never muted.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TrackMute {
    mask: u16,
}

impl TrackMute {
    pub const fn new() -> TrackMute {
        TrackMute { mask: 0 }
    }

    /// The one range rule: `E_RANGE` for a track the mask does not cover. `MuteClaims` asks it before it takes a row.
    pub fn check(track: u32) -> Result<(), Status> {
        if track < TRACKS {
            Ok(())
        } else {
            Err(E_RANGE)
        }
    }

    /// Mute `track`; `E_RANGE` for a track outside the mask.
    pub fn mute(&mut self, track: u32) -> Result<(), Status> {
        Self::check(track)?;
        self.mask |= 1 << track;
        Ok(())
    }

    /// Unmute `track`; `E_RANGE` for a track outside the mask.
    pub fn unmute(&mut self, track: u32) -> Result<(), Status> {
        Self::check(track)?;
        self.mask &= !(1 << track);
        Ok(())
    }

    /// Unmute every track.
    pub fn clear(&mut self) {
        self.mask = 0;
    }

    pub fn is_muted(&self, track: u32) -> bool {
        track < TRACKS && self.mask >> track & 1 != 0
    }

    pub fn is_empty(&self) -> bool {
        self.mask == 0
    }

    /// Also mute every track `other` mutes.
    pub fn merge(&mut self, other: &TrackMute) {
        self.mask |= other.mask;
    }
}

#[cfg(test)]
mod tests;
