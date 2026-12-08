//! The tail file of a long selection: the paths past the first `SEL_V1_PATHS`, which the two head sectors (`sel`) cannot hold. Big endian, one file per slot on the card; the head names
//! the slot and the low 24 bits of the file's CRC32 (`sel::TailRef`), so a tail that was written for another head is never taken for this one.
//!
//! ```text
//!  0  "DKST"   4  version 1   8  count (paths in the tail)   12  0   16  count x SEL_PATH bytes of paths   end  CRC32 over every byte before it
//! ```
//!
//! This is the one implementation of the format: the runtime writes and reads it, and the host tools link it.

use super::sel::{crc32, TailRef};
use super::{SEL_CEIL, SEL_PATH, SEL_V1_PATHS};

/// "DKST".
pub const MAGIC: u32 = 0x444b_5354;
pub const VERSION: u32 = 1;
const HEAD: usize = 16;
const CRC: usize = 4;
/// Most paths a tail holds: the selection's ceiling less the head's.
pub const TAIL_CEIL: usize = SEL_CEIL - SEL_V1_PATHS;
/// Most bytes of a tail file.
pub const MAX_BYTES: usize = Tail::bytes(TAIL_CEIL);

/// The owner of the tail format: its size, `encode` and `decode`.
pub struct Tail;

impl Tail {
    /// The bytes of a tail file of `count` paths.
    pub const fn bytes(count: usize) -> usize {
        HEAD + count * SEL_PATH + CRC
    }

    /// Where path `k` of the tail is in the file.
    pub const fn path_at(k: usize) -> usize {
        HEAD + k * SEL_PATH
    }

    /// Finish the tail file of `count` paths that are already in `file` at `path_at`: the header and the CRC are written, and the reference a head names the file with, for slot
    /// `slot`, is returned. `file` is at least `bytes(count)` long and `count` at most `TAIL_CEIL`.
    pub fn seal(file: &mut [u8], count: usize, slot: u32) -> TailRef {
        let len = Self::bytes(count);
        file[0..4].copy_from_slice(&MAGIC.to_be_bytes());
        file[4..8].copy_from_slice(&VERSION.to_be_bytes());
        file[8..12].copy_from_slice(&(count as u32).to_be_bytes());
        file[12..16].copy_from_slice(&[0; 4]);
        let crc = crc32(&file[..len - CRC]);
        file[len - CRC..len].copy_from_slice(&crc.to_be_bytes());
        TailRef {
            slot,
            tag: crc & 0x00ff_ffff,
        }
    }

    /// Write the tail file of `paths` (each `SEL_PATH` bytes, NUL terminated) into `out`, for slot `slot`; the same bytes `seal` makes of paths placed by hand.
    pub fn encode(paths: &[[u8; SEL_PATH]], slot: u32, out: &mut [u8]) -> TailRef {
        for (k, p) in paths.iter().enumerate() {
            out[Self::path_at(k)..Self::path_at(k + 1)].copy_from_slice(p);
        }
        Self::seal(out, paths.len(), slot)
    }

    /// The paths of a tail file read from the card, when `bytes` is exactly one valid tail written for the head's `tag`: magic, version, a count within `TAIL_CEIL`, the length the
    /// count gives, the CRC, the tag and every path NUL terminated and not empty.
    pub fn decode(bytes: &[u8], tag: u32) -> Option<TailPaths<'_>> {
        if bytes.len() < Self::bytes(0) || get(bytes, 0) != MAGIC || get(bytes, 4) != VERSION {
            return None;
        }
        let count = get(bytes, 8) as usize;
        if count > TAIL_CEIL || bytes.len() != Self::bytes(count) {
            return None;
        }
        let crc = get(bytes, bytes.len() - CRC);
        if crc != crc32(&bytes[..bytes.len() - CRC]) || crc & 0x00ff_ffff != tag {
            return None;
        }
        let paths = TailPaths {
            bytes: &bytes[HEAD..HEAD + count * SEL_PATH],
            count,
        };
        for k in 0..count {
            let p = paths.path(k);
            if p[0] == 0 || !p.contains(&0) {
                return None;
            }
        }
        Some(paths)
    }
}

/// The paths of a valid tail, in the bytes it was decoded from.
#[derive(Clone, Copy)]
pub struct TailPaths<'a> {
    bytes: &'a [u8],
    count: usize,
}

impl TailPaths<'_> {
    pub fn count(&self) -> usize {
        self.count
    }

    /// Path `k` of the tail (the selection's path `SEL_V1_PATHS + k`).
    pub fn path(&self, k: usize) -> &[u8; SEL_PATH] {
        self.bytes[k * SEL_PATH..(k + 1) * SEL_PATH]
            .try_into()
            .unwrap()
    }
}

fn get(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[cfg(test)]
mod tests;
