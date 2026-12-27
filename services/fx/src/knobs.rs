//! The knobs of the effect pages: the values in the kit's array against the DSP rows, the parameter rows, the glyphs.
//!
//! `Knobs`: the knob rows of the effect pages, their texts, the values in force and the defaults, and which effect's values each row holds (the rules over the project's part are in `row_values.rs`).
#[cfg(test)]
mod fake_part;
mod identity;
mod kit_arrays;
mod kit_values;
mod kit_words;
mod kits_loaded;
mod knob_glyphs;
mod lease;
mod module_values;
mod part_bytes;
mod part_entry;
mod part_window;
mod project_link;
mod row_values;
mod seed;
#[cfg(test)]
mod tests;
mod tick;
pub(crate) use kit_values::*;
pub use knob_glyphs::glyph_entry;
pub(crate) use module_values::register;
pub use module_values::{Notice, Notices};
#[cfg(target_arch = "m68k")]
pub use project_link::Real;
pub use project_link::{part_event, Absent, ProjectLink, BEFORE_FREEZE, INSTALLED};

use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;
use dkrt_svc_rows::RowTable;
use row_values::RowValues;

/// The owner of the knobs. All-zero bytes are its start state (no row leased, no value in force, nothing parked, the table closed): `Fx` makes it in place. The verbs are `lease` (write
/// the parameter rows of an effect), `seed` (give the kit the effect's defaults, or keep the user's values), `tick` (the UI-loop pass), `park` and `release` (an effect leaves).
pub struct Knobs {
    polls: u32,
    changes: u32,
    sent: u32,
    errors: u32,
    seeds: u32,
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
    /// Which effect's values each row holds (placed or parked), and the rules that move them between the kits and the project's part.
    values: RowValues,
    /// The key and the short name of the effect each row last got (what a notice names; the key is the identity the values are kept under).
    names: [(u32, [u8; 12]); MAX_FX],
    /// The reserve the project service was last told, and whether the part is registered (in `init`).
    told_reserve: u32,
    registered: bool,
    /// What the user was told and is not told again until the state changes: bit `k` the values of the effect in row `k` were not kept, bit 7 the part cannot be read.
    told: u8,
    /// The last pass found kits that the stock loader ran on. The save's call comes one pass after the project service saw the save, so a load that stock made in between is this.
    loaded_before: bool,
    /// An effect arrived while the kits could not be reached (no project yet): the next pass that can reach them installs the values of all placed effects, as an `installed` event does.
    install_due: bool,
    /// The platform table of the effects' knob rows, opened in `start_in`. A row is leased to the module whose effect it is, so the table says who has it; all-zero bytes are a
    /// closed table.
    rows: RowTable,
}

impl Knobs {
    /// Hand over the table of the knob rows, as `image::open_rows` opened it.
    pub fn bind(&mut self, rows: RowTable) {
        self.rows = rows;
        self.values = RowValues::new();
    }

    /// The parameter code of word `j` of effect row `k`: a row's words follow one another from the block's first code.
    ///
    /// # Safety
    /// The table of `core` is bound.
    pub(crate) unsafe fn row_code<C: CoreApi>(core: &C, k: usize, j: usize) -> u32 {
        iw(info(core), w::P_FIRST) + (k * WORDS + j) as u32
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

    /// Is word `j` of effect row `k` a knob of the loaded effect (not MIX, and not a word without one)?
    pub(crate) fn is_knob(&self, k: usize, j: usize) -> bool {
        j < usize::from(self.nknob[k])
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
