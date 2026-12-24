//! `plays`: the one rule that reads a step mask, shared by what the interrupt does with a mask ([`crate::shaping::step_masks::StepMasks`]) and by the edit that mutes the trigs a mask rests ([`crate::pattern::trig_edit::TrigEdit::mute_rested`]).
//!
//! A mask is one bit per step (16 bytes, bit `s % 8` of byte `s / 8`). The firmware's builder reduces the step it is given by the track's step list, `step % list`, so a mask published with a list count of `list` is indexed by the
//! reduced step; `list` 0 is a track with no list. A step the mask does not cover plays.
use crate::shaping::step_masks::{MASK_BYTES, STEPS};

/// Whether `step` plays under `bits` published with the step-list count `list`.
pub(crate) fn plays(bits: &[u8; MASK_BYTES], list: u8, step: u32) -> bool {
    let step = if list == 0 {
        step
    } else {
        step % u32::from(list)
    };
    step >= STEPS || bits[(step / 8) as usize] >> (step % 8) & 1 != 0
}

#[cfg(test)]
mod tests;
