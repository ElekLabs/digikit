//! The callback arguments of the ACTION and native page records the commit wrote, for `apply`.
use super::*;
use dkrt_sdk::limits;

/// The largest knob word: 127 units. A machine knob holds 0 to this, whatever wrote its record; the lowering of the builder calls and of a declaration keeps the same range.
pub const KNOB_WORD_MAX: u32 = 127 << 8;

/// The most click actions and canvas pages of one module: the room of their callback arguments. The load check refuses more (`record_rules::Acc`).
pub const MAX_CLICKS: usize = 32;
pub const MAX_NATIVE_PAGES: usize = 8;

/// The callback arguments of the ACTION and native page records `lower` wrote, in record order (`apply` reads them through `take_args`).
pub struct ApplyArgs {
    pub click: [u32; MAX_CLICKS],
    pub native: [u32; MAX_NATIVE_PAGES],
    /// the `dk_glyph` address of each PARAM record, in file order (0: none)
    pub glyph: [u32; limits::PARAM_ROWS],
    /// the display step of each PARAM record of the tune role, in file order (`tune_step`: eighths of a semitone for each unit of the value; 0: not a tune parameter)
    pub tune: [u8; limits::PARAM_ROWS],
    /// the bound of each PARAM record that is the lower of its pair, in file order: (the upper's file index + 1, 0: none; the gap in raw words)
    pub bound: [(u8, u8); limits::PARAM_ROWS],
    /// whether no LFO may move each PARAM record, in file order
    pub no_lfo: [bool; limits::PARAM_ROWS],
    /// the offered and retired options of each PARAM record that is a list, in file order (0 and 0: no list)
    pub options: [(u32, u32); limits::PARAM_ROWS],
    /// of each PARAM record that depends on a list, in file order: (the list's file index + 1, 0: none; its default word)
    pub depends: [(u8, i16); limits::PARAM_ROWS],
}

pub fn apply_args(b: &Collection, p: &Profile, plan: &Plan) -> ApplyArgs {
    let mut a = ApplyArgs {
        click: [0; MAX_CLICKS],
        native: [0; MAX_NATIVE_PAGES],
        glyph: [0; limits::PARAM_ROWS],
        tune: [0; limits::PARAM_ROWS],
        bound: [(0, 0); limits::PARAM_ROWS],
        no_lfo: [false; limits::PARAM_ROWS],
        options: [(0, 0); limits::PARAM_ROWS],
        depends: [(0, 0); limits::PARAM_ROWS],
    };
    let mut n = 0;
    let mut i = 0;
    while i < b.nparam {
        if b.params[i].click != 0 && plan.file[i] != u8::MAX {
            // a click past the room is refused by the load check, which runs before `apply` reads this
            if let Some(arg) = a.click.get_mut(n) {
                *arg = b.params[i].click_arg;
            }
            n += 1;
        }
        i += 1;
    }
    let mut k = 0;
    while k < plan.nfile && k < limits::PARAM_ROWS {
        let q = &b.params[plan.of_file[k] as usize];
        a.glyph[k] = q.glyph;
        a.tune[k] = tune_step(q, p);
        a.no_lfo[k] = q.no_lfo;
        a.options[k] = (q.offered, q.retired);
        if q.depends != 0 {
            let list = plan.file[q.depends as usize - 1].wrapping_add(1);
            a.depends[k] = (list, q.def as i16);
        }
        // the lower row of a pair carries the bound: its partner's file index + 1 (a partner that is not in the file wraps to none)
        if q.bound > plan.of_file[k] + 1 {
            a.bound[k] = (plan.file[q.bound as usize - 1].wrapping_add(1), q.bound_gap);
        }
        k += 1;
    }
    n = 0;
    let mut m = 0;
    while m < b.nm {
        let mut i = 0;
        while i < b.np {
            let g = &b.pages[i];
            if g.owner as usize == m && g.canvas {
                // a page past the room is refused by the load check, as above
                if let Some(arg) = a.native.get_mut(n) {
                    *arg = g.arg;
                }
                n += 1;
            }
            i += 1;
        }
        m += 1;
    }
    a
}
