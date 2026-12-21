//! `Knobs`: the knob rows of the effect pages, their texts, the values in force and the defaults, and the values parked for a reload.
use crate::image::*;
use dkrt_abi::dsp::MAX_FX;
use dkrt_svc_rows::RowTable;

/// The owner of the knobs. All-zero bytes are its start state (no row leased, no value in force, nothing parked, the table closed): `Fx` makes it in place. The verbs are `lease` (write
/// the parameter rows of an effect), `seed` (give the kit the effect's defaults, or keep the user's values), `tick` (the UI-loop pass), `park` and `release` (an effect leaves).
pub struct Knobs {
    /// The kit object whose array the values were last put in or read from (0: none seen yet).
    pub(super) kit: u32,
    pub(super) polls: u32,
    pub(super) changes: u32,
    pub(super) sent: u32,
    pub(super) errors: u32,
    pub(super) seeds: u32,
    /// The live kit pointer changed to a kit object that had the mark (a pattern change back to a kit we know).
    pub(super) adopts: u32,
    /// Knobs of the page (the words p0 .. p(n-1)); MIX is word 7.
    pub(super) nknob: [u8; MAX_FX],
    /// The raw value (0 .. 0x7f00, as the kit's array holds it) in force, the one handed to the link as the word's live value (`want`) and the one the DSP has
    /// taken (`dsp`; -1: none).
    pub(super) cur: [[i32; WORDS]; MAX_FX],
    pub(super) want: [[i32; WORDS]; MAX_FX],
    pub(super) dsp: [[i32; WORDS]; MAX_FX],
    /// The record's default raw values (knob j, MIX): what a kit gets that holds no values of this effect.
    pub(super) def: [[i32; WORDS]; MAX_FX],
    /// The effect ID of each row (the record's; 0: no effect), as the kit hooks have it.
    pub(super) id: [u32; MAX_FX],
    /// The float range of knob j: its minimum and its span max - min (f32 bits).
    pub(super) min: [[u32; KNOBS]; MAX_FX],
    pub(super) span: [[u32; KNOBS]; MAX_FX],
    /// The strings the parameter rows point to: the name and the short name of each word.
    pub(super) name: [[u8; 32]; MAX_FX * WORDS],
    pub(super) short: [[u8; 16]; MAX_FX * WORDS],
    /// What `park` found at a row, one stamp for each row: the effect ID that left (0: none), a hash of the module's name, the live kit object, and the count of kit loads and
    /// initialisations at that time. A load of the same effect of the same module into the row finds the user's values still in the kit's array and keeps them (`seed`),
    /// unless a kit was loaded or the live kit changed in between. A row another module's effect takes, or one that is removed again, has its own stamp.
    pub(super) parked_id: [u32; MAX_FX],
    pub(super) parked_mod: [u32; MAX_FX],
    pub(super) parked_kit: [u32; MAX_FX],
    pub(super) parked_hooks: [u32; MAX_FX],
    /// The platform table of the effects' knob rows, opened in `start_in`. A row is leased to the module whose effect it is, so the table says who has it; all-zero bytes are a
    /// closed table.
    pub(super) rows: RowTable,
    /// The glyph table the knob method reads.
    pub(super) glyphs: super::knob_glyphs::KnobGlyphs,
}

impl Knobs {
    /// Hand over the table of the knob rows, as `image::open_rows` opened it.
    pub fn bind(&mut self, rows: RowTable) {
        self.rows = rows;
    }

    /// Words of effect row `k` that exist: its knobs and MIX.
    #[inline(never)]
    pub(super) fn has_word(&self, k: usize, j: usize) -> bool {
        j == WORDS - 1 || j < self.nknob[k] as usize
    }

    /// The counters and the values of row 0 into `DKRT_FX_COUNTS`.
    pub(super) fn publish_counts(&self) {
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
        super::mix_value(self.def[k][WORDS - 1])
    }
}
