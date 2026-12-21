//! `DKRT_FX_COUNTS`: the few words the device tests read by name. Each owner writes its own fields (`Knobs`, `Sends`, `Pages`); nothing in the service reads them.
use super::*;
use core::ptr::addr_of_mut;
use dkrt_abi::dsp::MAX_FX;

/// What a device test reads of the service: the link counters of the knobs, the restores of the send amounts, who owns each page, and the values of effect row 0. All words are 32 bits,
/// in this order (the TypeScript side names the offsets: `tests/regression/runtime/fx-pages-ui.ts`).
#[repr(C)]
pub struct FxCounts {
    /// Knob values the link confirmed (`Knobs`).
    pub knobs_sent: u32,
    /// Live writes the link failed (`Knobs`).
    pub knobs_errors: u32,
    /// Kit arrays that were given the defaults of the effects (`Knobs`).
    pub knobs_seeds: u32,
    /// Sound arrays that were given the stored send amounts back (`Sends`).
    pub sends_restores: u32,
    /// For each effect row, the module record + 1 whose effect has a page in it, else 0 (`Pages`).
    pub page_owner: [u8; MAX_FX],
    /// Effect row 0: the raw value of each word in force, and the value the DSP has taken (-1: none) (`Knobs`).
    pub row0_values: [i32; WORDS],
    pub row0_taken: [i32; WORDS],
}

#[no_mangle]
pub static mut DKRT_FX_COUNTS: FxCounts = FxCounts {
    knobs_sent: 0,
    knobs_errors: 0,
    knobs_seeds: 0,
    sends_restores: 0,
    page_owner: [0; MAX_FX],
    row0_values: [0; WORDS],
    row0_taken: [0; WORDS],
};

/// The block, for its one writer of each field.
pub(crate) fn counts() -> &'static mut FxCounts {
    // SAFETY: the UI task writes the block; a device test reads words of it
    unsafe { &mut *addr_of_mut!(DKRT_FX_COUNTS) }
}
