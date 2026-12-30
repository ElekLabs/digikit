//! Bounded native mono sample decoder. The canonical file layout is shared with
//! `packages/dksample/src/native.rs`. Output words are IEEE float32 bits; decoding
//! uses integer arithmetic only, including on ColdFire.
use crate::{E_FORMAT, E_TOO_BIG};

pub const MAX_FRAMES: usize = 8192;
pub const HEADER_BYTES: usize = 64;
pub const TRAILER_BYTES: usize = 16;
pub const MAX_FILE_BYTES: usize = HEADER_BYTES + MAX_FRAMES * 2 + TRAILER_BYTES;
pub const RATE: u32 = 48_000;

fn be32(bytes: &[u8], at: usize) -> u32 {
    ((bytes[at] as u32) << 24)
        | ((bytes[at + 1] as u32) << 16)
        | ((bytes[at + 2] as u32) << 8)
        | bytes[at + 3] as u32
}

/// Validate the complete canonical native file, rejecting empty/stereo/non-48 kHz
/// files and nonzero reserved header or trailer bytes. No partial success.
pub fn native_frames(input: &[u8]) -> Result<u32, i32> {
    if input.len() > MAX_FILE_BYTES {
        return Err(E_TOO_BIG);
    }
    if input.len() < HEADER_BYTES + TRAILER_BYTES || input[1] != 0 || be32(input, 8) != RATE {
        return Err(E_FORMAT);
    }
    let pcm = be32(input, 4) as usize;
    if pcm == 0 || pcm & 1 != 0 || pcm != input.len() - HEADER_BYTES - TRAILER_BYTES {
        return Err(E_FORMAT);
    }
    let mut i = 0;
    while i < HEADER_BYTES {
        if !(4..12).contains(&i) && input[i] != if i == 0x14 { 0x7f } else { 0 } {
            return Err(E_FORMAT);
        }
        i += 1;
    }
    i = HEADER_BYTES + pcm;
    while i < input.len() {
        if input[i] != 0 {
            return Err(E_FORMAT);
        }
        i += 1;
    }
    Ok((pcm / 2) as u32)
}

/// Header-only check of a native file of `size` bytes whose first `HEADER_BYTES` bytes are `header`, for the per-track table (mono or
/// stereo, any length that fits the pool): returns `(frames, channels)`. Checks only what the stock loader reads (finding 14): byte 1 is 0
/// for mono and 1 for stereo (interleaved PCM16, finding 81 arithmetic: pcm bytes = frames * 2 * channels), the PCM length (bytes 4..8)
/// and the rate (8..12, 48 kHz). Files written by Elektron Transfer carry other header bytes, so those are not checked. The trailer is
/// not required: the size must only hold header + pcm.
pub fn native_header(header: &[u8], size: u32) -> Result<(u32, u32), i32> {
    if header.len() < HEADER_BYTES || header[1] > 1 || be32(header, 8) != RATE {
        return Err(E_FORMAT);
    }
    let channels = header[1] as u32 + 1;
    let pcm = be32(header, 4);
    if pcm == 0 || pcm % (2 * channels) != 0 || (size as u64) < HEADER_BYTES as u64 + pcm as u64 {
        return Err(E_FORMAT);
    }
    Ok((pcm / (2 * channels), channels))
}

/// Decode signed PCM16 normalized by 32768 into float32 words. The entire file
/// and destination capacity are checked before any output word is written.
pub fn decode_native(input: &[u8], output: &mut [u32]) -> Result<u32, i32> {
    let frames = native_frames(input)?;
    if output.len() < frames as usize {
        return Err(E_TOO_BIG);
    }
    let mut i = 0;
    while i < frames as usize {
        let at = HEADER_BYTES + i * 2;
        let signed = (((input[at] as u16) << 8) | input[at + 1] as u16) as i16 as i32;
        let magnitude = if signed < 0 { -signed } else { signed } as u32;
        let mut bits = 0;
        if magnitude != 0 {
            let top = 31 - magnitude.leading_zeros();
            bits = ((top + 112) << 23) | ((magnitude << (23 - top)) & 0x7fffff);
            if signed < 0 {
                bits |= 0x80000000;
            }
        }
        output[i] = bits;
        i += 1;
    }
    Ok(frames)
}

#[cfg(test)]
mod tests;
