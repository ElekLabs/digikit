//! The effect pages state `FxpState` and its static `DKRT_FXP`.

use super::*;
use core::ptr::addr_of_mut;
use dkrt_abi::dsp::MAX_FX;

/// The effect pages' state: who owns each page (module record + 1), the values in force, and the strings the rows point to.
#[repr(C, align(4))]
pub struct FxpState {
    pub magic: u32,
    /// The kit object whose array the values were last put in or read from (0: none seen yet).
    pub kit: u32,
    pub polls: u32,
    pub changes: u32,
    pub sent: u32,
    pub errors: u32,
    pub seeds: u32,
    pub owner: [u8; MAX_FX],
    /// Knobs of the page (the words p0 .. p(n-1)); MIX is word 7.
    pub nknob: [u8; MAX_FX],
    /// The raw value (0 .. 0x7f00, as the kit's array holds it) in force, the one handed to the link as the word's live value (`want`) and the one the DSP has
    /// taken (`dsp`; -1: none).
    pub cur: [[i32; WORDS]; MAX_FX],
    pub want: [[i32; WORDS]; MAX_FX],
    pub dsp: [[i32; WORDS]; MAX_FX],
    /// The record's default raw values (knob j, MIX): what a kit gets that holds no values of this effect.
    pub def: [[i32; WORDS]; MAX_FX],
    /// The effect ID of each row (the record's; 0: no effect), as the kit hooks have it.
    pub id: [u32; MAX_FX],
    /// The live kit pointer changed to a kit object that had the mark (a pattern change back to a kit we know).
    pub adopts: u32,
    /// The float range of knob j: its minimum and its span max - min (f32 bits).
    pub min: [[u32; KNOBS]; MAX_FX],
    pub span: [[u32; KNOBS]; MAX_FX],
    pub(crate) tab: [[u8; TEXT]; MAX_FX],
    pub(crate) title: [[u8; TEXT]; MAX_FX],
    pub(crate) name: [[u8; 32]; MAX_FX * WORDS],
    pub(crate) short: [[u8; 16]; MAX_FX * WORDS],
    pub(crate) rep_tab: [[u8; REP_SIZE]; MAX_FX],
    pub(crate) rep_title: [[u8; REP_SIZE]; MAX_FX],
    /// What `remove` found at a row, one stamp for each row: the effect ID that left (0: none), a hash of the module's name, the live kit object, and the count of kit loads and
    /// initialisations at that time. A load of the same effect of the same module into the row finds the user's values still in the kit's array and keeps them (`apply`),
    /// unless a kit was loaded or the live kit changed in between. A row another module's effect takes, or one that is removed again, has its own stamp.
    pub(crate) parked_id: [u32; MAX_FX],
    pub(crate) parked_mod: [u32; MAX_FX],
    pub(crate) parked_kit: [u32; MAX_FX],
    pub(crate) parked_hooks: [u32; MAX_FX],
    /// The platform tables of the effects' knob rows and of the send knobs' rows, opened in `bind` (`start_in`). A row of either is leased to the module whose effect it is, so the table
    /// says who has it; all-zero bytes are closed tables.
    pub(crate) knob_rows: dkrt_svc_rows::RowTable,
    pub(crate) send_rows: dkrt_svc_rows::RowTable,
    /// The glyph of each knob of a loaded effect, by parameter code; all-zero bytes are an empty table.
    pub(crate) glyphs: dkrt_svc_bitmap::glyph::GlyphTable<{ MAX_FX * KNOBS }>,
}

#[no_mangle]
pub static mut DKRT_FXP: FxpState = unsafe { core::mem::zeroed() };

pub(crate) fn fs() -> &'static mut FxpState {
    unsafe { &mut *addr_of_mut!(DKRT_FXP) }
}

/// The platform table of the send knobs' rows, as `bind_rows` opened it (closed: every verb refuses).
pub(crate) fn send_rows() -> dkrt_svc_rows::RowTable {
    fs().send_rows
}

/// The module record + 1 that owns the page of effect row `k` (0: no page).
#[inline]
pub fn page_owner(k: usize) -> u8 {
    if k < MAX_FX {
        fs().owner[k]
    } else {
        0
    }
}

/// Host tests: effect row `k` belongs to module record `owner` - 1 (0: free), as `apply` leaves it.
#[cfg(test)]
pub(crate) fn set_page_owner_for_test(k: usize, owner: u8) {
    fs().owner[k] = owner;
}
