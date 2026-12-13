//! `PassNumber`: the pass of a track as the modules and the step masks count it, 28 bits.
//!
//! The firmware's per-track counter is a `u32`, but a pass event carries it in the upper 28 bits (`pass << 4 | track`), so a module never sees more. The masks it publishes and the
//! counter the interrupt reads meet in this width: `of` cuts a counter to it, `behind` orders two numbers across the wrap at 2^28, `event` packs a pass and a track. One owner, so no
//! other file shifts or masks a pass.

/// Bits of a pass number.
const BITS: u32 = 28;
const MASK: u32 = (1 << BITS) - 1;
/// Passes apart that still count as "earlier" (half the range).
const HALF: u32 = 1 << (BITS - 1);

pub struct PassNumber;

impl PassNumber {
    /// `raw` (a firmware counter, or a number a module computed) as a pass number: its low 28 bits.
    pub fn of(raw: u32) -> u32 {
        raw & MASK
    }

    /// Whether `now` is a pass after `earlier`, less than half the range on, across the wrap (equal numbers are not).
    pub fn behind(earlier: u32, now: u32) -> bool {
        let apart = Self::of(now.wrapping_sub(earlier));
        apart != 0 && apart < HALF
    }

    /// The event a pass callback gets: the pass in the upper 28 bits, the track (below 16) in the low 4.
    pub fn event(pass: u32, track: u32) -> u32 {
        Self::of(pass) << 4 | (track & 0xf)
    }
}

#[cfg(test)]
mod tests;
