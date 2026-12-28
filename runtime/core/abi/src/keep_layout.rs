//! The layout of the keep area (`[digikit] keep_base`, `keep_bytes`): the RAM a soft reset keeps. The one place that says who has which bytes of it, for the resident core
//! and the system package alike. A region that overlaps the next one, or does not fit the area of a device, does not compile; each owner asserts that what it puts in its
//! region fits it.
use crate::profiles;

/// A region of the keep area: its offset from `keep_base` and its size.
#[derive(Clone, Copy)]
pub struct Region {
    pub at: u32,
    pub bytes: u32,
}

/// The record of a crash, a DSP stop or a panic (the resident core, `fault.rs`).
pub const CRASH_RECORD: Region = Region {
    at: 0,
    bytes: 0x400,
};
/// The modules the user removed (the system package, `removed_modules::RemovedModules`).
pub const REMOVED_MODULES: Region = Region {
    at: 0xd00,
    bytes: 0x200,
};
/// The word that tells whether the RAM was kept (the resident core, `fault::keep_probe`).
pub const RAM_PROBE: Region = Region {
    at: 0xf00,
    bytes: 0x10,
};

/// Every region, by offset.
const REGIONS: [Region; 3] = [CRASH_RECORD, REMOVED_MODULES, RAM_PROBE];

const _: () = {
    let mut i = 1;
    while i < REGIONS.len() {
        assert!(REGIONS[i - 1].at + REGIONS[i - 1].bytes <= REGIONS[i].at);
        i += 1;
    }
    let last = REGIONS[REGIONS.len() - 1];
    let mut d = 0;
    while d < profiles::ALL.len() {
        assert!(last.at + last.bytes <= profiles::ALL[d].keep_bytes);
        d += 1;
    }
};
