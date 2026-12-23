//! The knobs of the effect pages: the values in the kit's array against the DSP rows, the parameter rows, the glyphs.
//!
//! `Knobs`: the knob rows of the effect pages, their texts, the values in force and the defaults, and the values parked for a reload.
mod kit_values;
mod knob_glyphs;
mod lease;
// The values in the project's part (design section 9): host-tested, not yet called by the service, so nothing of them is linked into the file.
#[cfg(test)]
mod fake_part;
#[allow(dead_code)]
mod identity;
#[allow(dead_code)]
mod kit_words;
#[allow(dead_code)]
mod part_bytes;
#[allow(dead_code)]
mod part_entry;
#[allow(dead_code)]
mod part_window;
#[allow(dead_code)]
mod row_values;
mod seed;
#[cfg(test)]
mod tests;
mod tick;
pub(crate) use kit_values::*;
pub use knob_glyphs::glyph_entry;

use crate::image::*;
use dkrt_abi::dsp::MAX_FX;
use dkrt_svc_rows::RowTable;

/// The owner of the knobs. All-zero bytes are its start state (no row leased, no value in force, nothing parked, the table closed): `Fx` makes it in place. The verbs are `lease` (write
/// the parameter rows of an effect), `seed` (give the kit the effect's defaults, or keep the user's values), `tick` (the UI-loop pass), `park` and `release` (an effect leaves).
pub struct Knobs {
    /// The kit object whose array the values were last put in or read from (0: none seen yet).
    kit: u32,
    polls: u32,
    changes: u32,
    sent: u32,
    errors: u32,
    seeds: u32,
    /// The live kit pointer changed to a kit object that had the mark (a pattern change back to a kit we know).
    adopts: u32,
    /// Knobs of the page (the words p0 .. p(n-1)); MIX is word 7.
    nknob: [u8; MAX_FX],
    /// The raw value (0 .. 0x7f00, as the kit's array holds it) in force, the one handed to the link as the word's live value (`want`) and the one the DSP has
    /// taken (`dsp`; -1: none).
    cur: [[i32; WORDS]; MAX_FX],
    want: [[i32; WORDS]; MAX_FX],
    dsp: [[i32; WORDS]; MAX_FX],
    /// The record's default raw values (knob j, MIX): what a kit gets that holds no values of this effect.
    def: [[i32; WORDS]; MAX_FX],
    /// The effect ID of each row (the record's; 0: no effect), as the kit hooks have it.
    id: [u32; MAX_FX],
    /// The float range of knob j: its minimum and its span max - min (f32 bits).
    min: [[u32; KNOBS]; MAX_FX],
    span: [[u32; KNOBS]; MAX_FX],
    /// The strings the parameter rows point to: the name and the short name of each word.
    name: [[u8; 32]; MAX_FX * WORDS],
    short: [[u8; 16]; MAX_FX * WORDS],
    /// What `park` found at a row, one stamp for each row: the effect ID that left (0: none), a hash of the module's name, the live kit object, and the count of kit loads and
    /// initialisations at that time. A load of the same effect of the same module into the row finds the user's values still in the kit's array and keeps them (`seed`),
    /// unless a kit was loaded or the live kit changed in between. A row another module's effect takes, or one that is removed again, has its own stamp.
    parked_id: [u32; MAX_FX],
    parked_mod: [u32; MAX_FX],
    parked_kit: [u32; MAX_FX],
    parked_hooks: [u32; MAX_FX],
    /// The platform table of the effects' knob rows, opened in `start_in`. A row is leased to the module whose effect it is, so the table says who has it; all-zero bytes are a
    /// closed table.
    rows: RowTable,
}

impl Knobs {
    /// Hand over the table of the knob rows, as `image::open_rows` opened it.
    pub fn bind(&mut self, rows: RowTable) {
        self.rows = rows;
    }

    /// Words of effect row `k` that exist: its knobs and MIX.
    #[inline(never)]
    fn has_word(&self, k: usize, j: usize) -> bool {
        identity::has_word(self.nknob[k] as usize, j)
    }

    /// The counters and the values of row 0 into `DKRT_FX_COUNTS`.
    fn publish_counts(&self) {
        let c = counts();
        c.knobs_sent = self.sent;
        c.knobs_errors = self.errors;
        c.knobs_seeds = self.seeds;
        c.row0_values = self.cur[0];
        c.row0_taken = self.dsp[0];
    }

    /// The float range of knob `j` of effect row `k`: its minimum and its span (f32 bits).
    pub fn range(&self, k: usize, j: usize) -> (u32, u32) {
        (self.min[k][j], self.span[k][j])
    }

    /// The record's default raw value of word `j` of effect row `k`.
    pub fn default_raw(&self, k: usize, j: usize) -> i32 {
        self.def[k][j]
    }

    /// The MIX word effect row `k` starts with: the record's default as a float.
    pub fn mix_word(&self, k: usize) -> u32 {
        self::mix_value(self.def[k][WORDS - 1])
    }
}
