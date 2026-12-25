//! What a reload of the service hands to its next copy: the sticky map (machine key hash and number) and the machine rows that read MISSING, so a number an open project still
//! names stays reserved and its placeholder is held again when the copy starts. Bytes of this layout only (all integers big-endian): `MAP_N` map words, then one word with a bit
//! for each machine row (bit k: row k reads MISSING). `VERSION` changes when the layout does; a carry that does not parse is refused whole and the copy starts as a first
//! start does (the map from the settings key, the placeholders from the next UI pass).
use crate::registry::MAX_MACH;
use dkrt_sdk::sel::MAP_N;

/// The layout of the carried bytes.
pub const VERSION: u16 = 1;

/// The bytes `export` writes.
pub const BYTES: usize = 4 * MAP_N + 4;

/// The carry of a copy: the map the old copy handed over, kept until the first plan of numbers uses it. All-zero bytes are the state with nothing carried.
pub struct Carry {
    map: [u32; MAP_N],
    present: bool,
}

impl Carry {
    pub const fn new() -> Carry {
        Carry {
            map: [0; MAP_N],
            present: false,
        }
    }

    /// The bytes of `map` and the MISSING rows `held` (bit k: machine row k), into `out` (`BYTES` long at least): the count written.
    pub(crate) fn encode(map: &[u32; MAP_N], held: u32, out: &mut [u8]) -> usize {
        let mut at = 0;
        for word in map.iter().copied().chain(core::iter::once(held)) {
            out[at..at + 4].copy_from_slice(&word.to_be_bytes());
            at += 4;
        }
        at
    }

    /// The map and the MISSING rows of carried bytes; none for bytes of another length or a row past the machine rows.
    pub(crate) fn decode(bytes: &[u8]) -> Option<([u32; MAP_N], u32)> {
        if bytes.len() != BYTES {
            return None;
        }
        let word = |i: usize| {
            u32::from_be_bytes([
                bytes[4 * i],
                bytes[4 * i + 1],
                bytes[4 * i + 2],
                bytes[4 * i + 3],
            ])
        };
        let held = word(MAP_N);
        if MAX_MACH < 32 && held >> MAX_MACH != 0 {
            return None;
        }
        let mut map = [0u32; MAP_N];
        for (i, w) in map.iter_mut().enumerate() {
            *w = word(i);
        }
        Some((map, held))
    }

    /// Keep the map the old copy handed over for the next plan of numbers.
    pub(crate) fn keep(&mut self, map: [u32; MAP_N]) {
        self.map = map;
        self.present = true;
    }

    /// The kept map, once: the plan that takes it is the one that numbers the modules of the reload; later plans read the settings key.
    pub(crate) fn take(&mut self) -> Option<[u32; MAP_N]> {
        core::mem::take(&mut self.present).then_some(self.map)
    }
}

impl Default for Carry {
    fn default() -> Carry {
        Carry::new()
    }
}

#[cfg(test)]
mod tests;
