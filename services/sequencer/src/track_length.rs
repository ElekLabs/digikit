//! `TrackLength`: how many steps a track plays before it wraps, by the firmware's own rule (finding 196 sections 2 and 5; the per-tick handler's wrap tests).
//!
//! The rule, in the order the firmware applies it to the pass counter:
//! 1. a non-zero step-list count of the track is the length of the pass (the list's steps are all it plays);
//! 2. else, when the pattern's mode byte is non-zero, the track's own length;
//! 3. else the pattern's length.
//!
//! The fields come from [`PatternFields`] (a seam: the firmware in the service file, a table in the tests), read once per call. The step list counts because the pass counter, and so the pass clock and the
//! step mask of a module, advance when the list wraps, not when the length does; the step a builder call names is the position in the pass, which the mask indexes.
//!
//! Widths as the firmware compares them: the list count is an unsigned byte; the two length words are signed 16-bit, compared with a counter that is at least 1, so a word of 0 or below (0x8000 and above
//! included) wraps at every tick, which is a pass of one step.
use crate::pattern_fields::PatternFields;
use core::marker::PhantomData;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_RANGE;

/// The longest track (steps).
pub const MAX_STEPS: u32 = 128;

pub struct TrackLength<F: PatternFields>(PhantomData<F>);

impl<F: PatternFields> TrackLength<F> {
    /// The length of `track`'s pass, 1 to [`MAX_STEPS`]. The errors of [`PatternFields::read`] (`E_NOT_FOUND` for a port without the fields, `E_BUSY` for no live pattern, `E_RANGE` for a track
    /// outside the firmware's table), and `E_RANGE` for a length above the step table (a pattern being rebuilt: the caller asks again).
    pub fn of(track: u32) -> Result<u32, Status> {
        let f = F::read(track)?;
        let steps = if f.step_list != 0 {
            i32::from(f.step_list)
        } else if f.mode != 0 {
            i32::from(f.track_length)
        } else {
            i32::from(f.pattern_length)
        };
        match u32::try_from(steps.max(1)) {
            Ok(n) if n <= MAX_STEPS => Ok(n),
            _ => Err(E_RANGE),
        }
    }
}

#[cfg(test)]
mod tests;
