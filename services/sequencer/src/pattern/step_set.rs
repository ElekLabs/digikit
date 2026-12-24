//! `StepSet`: a set of the 128 steps of a track, 16 bytes (bit `s % 8` of byte `s / 8`, the order of the SDK's masks).
//!
//! It is a plain byte array and not a `u128`: the ColdFire has no 128-bit integers, and the service file's build of them fails at run time (a wild return from the first call that moved one).
use crate::shaping::step_masks::{MASK_BYTES, STEPS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepSet([u8; MASK_BYTES]);

impl StepSet {
    pub const fn from_bytes(bytes: [u8; MASK_BYTES]) -> StepSet {
        StepSet(bytes)
    }

    pub const fn bytes(&self) -> [u8; MASK_BYTES] {
        self.0
    }

    /// The steps below `length` (all 128 from 128 on).
    pub fn below(length: u32) -> StepSet {
        (0..length.min(STEPS)).fold(StepSet::default(), |set, step| set.with(step))
    }

    /// Whether `step` is in the set.
    pub fn has(&self, step: u32) -> bool {
        step < STEPS && self.0[(step / 8) as usize] >> (step % 8) & 1 != 0
    }

    /// The set with `step` added (itself for a step past the table).
    pub fn with(mut self, step: u32) -> StepSet {
        if step < STEPS {
            self.0[(step / 8) as usize] |= 1 << (step % 8);
        }
        self
    }

    /// The steps of both.
    pub fn and(&self, other: &StepSet) -> StepSet {
        self.zip(other, |a, b| a & b)
    }

    /// The steps of either.
    pub fn or(&self, other: &StepSet) -> StepSet {
        self.zip(other, |a, b| a | b)
    }

    /// The steps of this set that are not in `other`.
    pub fn without(&self, other: &StepSet) -> StepSet {
        self.zip(other, |a, b| a & !b)
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&b| b == 0)
    }

    fn zip(&self, other: &StepSet, f: impl Fn(u8, u8) -> u8) -> StepSet {
        let mut out = [0u8; MASK_BYTES];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = f(self.0[i], other.0[i]);
        }
        StepSet(out)
    }
}

#[cfg(test)]
mod tests;
