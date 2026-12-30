//! `StepMask`: one step mask of a track and the one rule that reads it, shared by what the interrupt does with a mask ([`crate::shaping::step_masks::StepMasks`]) and by the edit that mutes the trigs a mask rests
//! ([`crate::pattern::trig_edit::TrigEdit::mute_rested`]).
//!
//! A mask is one bit per step (16 bytes, bit `s % 8` of byte `s / 8`). The firmware's builder reduces the step it is given by the track's step list, `step % list`, so a mask published with a list count of `list` is indexed by the
//! reduced step; `list` 0 is a track with no list. A step the mask does not cover plays.

/// Bytes of one mask.
pub const MASK_BYTES: usize = 16;
/// Steps a mask covers; a step at or above it always plays.
pub const STEPS: u32 = (MASK_BYTES * 8) as u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StepMask {
    bits: [u8; MASK_BYTES],
    /// The step-list count of the track when the mask was published (1 to 128), 0 for a track with no list. The builder's step runs to the track length, not the list count, so the bit index is
    /// `step % list`, the position in the pass, as the firmware's builder reduces it. When the count does not divide the length, the position restarts where the step wraps, as it does in the firmware.
    list: u8,
}

impl StepMask {
    pub const fn new(bits: [u8; MASK_BYTES], list: u8) -> StepMask {
        StepMask { bits, list }
    }

    /// Whether `step` plays under this mask.
    pub fn plays(&self, step: u32) -> bool {
        let step = if self.list == 0 {
            step
        } else {
            step % u32::from(self.list)
        };
        step >= STEPS || self.bits[(step / 8) as usize] >> (step % 8) & 1 != 0
    }
}

#[cfg(test)]
mod tests;
