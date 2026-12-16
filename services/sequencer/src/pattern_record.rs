//! `Layout`: where the four fields of a track's wrap test sit in a pattern record, and how they are read ([`Layout::fields`]).
//!
//! The service file gives the numbers from the port and the bytes from the firmware's memory; this crate names no address. A record size can be odd (0x499 on Syntakt, 0x6a5 on DT2 and DN2), so a
//! 16-bit field of an odd track sits at an odd address, where an aligned 16-bit load is not defined: every field is read a byte at a time ([`Bytes`]), the words big-endian as the ColdFire stores them.
use crate::pattern_fields::TrackFields;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_BUSY;

/// The pattern record a track plays, from the firmware's flag byte for the track and its two pattern pointers (finding 196 section 15; the same rule on Syntakt, DT2 and DN2).
///
/// The per-tick handler keeps the live pattern and the one before it. During a queued pattern switch the flag counts the steps the track still plays on the previous pattern: positive, the
/// previous one; 0 (one step, where the firmware itself is split) and -1 (no switch pending), the live one. A record that is not there (a null pointer: before the first start the previous
/// pointer is null, and the flag is 0) is `E_BUSY`, but only the chosen one is looked at.
pub fn pattern_in_use(flag: i8, live: usize, previous: usize) -> Result<usize, Status> {
    match if flag > 0 { previous } else { live } {
        0 => Err(E_BUSY),
        base => Ok(base),
    }
}

/// The firmware's memory, a byte at a time.
pub trait Bytes {
    fn byte(addr: usize) -> u8;
}

/// The offsets that place the four fields: the pattern's header holds `mode` and `pattern_length`, the track's record (`record_size` bytes each, from the pattern's start) holds `track_length` and `step_list`.
pub struct Layout {
    record_size: usize,
    track_length: usize,
    step_list: usize,
    pattern_length: usize,
    mode: usize,
}

impl Layout {
    pub const fn new(
        record_size: usize,
        track_length: usize,
        step_list: usize,
        pattern_length: usize,
        mode: usize,
    ) -> Self {
        Self {
            record_size,
            track_length,
            step_list,
            pattern_length,
            mode,
        }
    }

    /// The fields of `track` in the pattern at `pattern`: one record, read in this call.
    pub fn fields<B: Bytes>(&self, pattern: usize, track: u32) -> TrackFields {
        let record = pattern + track as usize * self.record_size;
        let word = |addr: usize| i16::from_be_bytes([B::byte(addr), B::byte(addr + 1)]);
        TrackFields {
            mode: B::byte(pattern + self.mode),
            pattern_length: word(pattern + self.pattern_length),
            track_length: word(record + self.track_length),
            step_list: B::byte(record + self.step_list),
        }
    }
}

#[cfg(test)]
mod tests;
