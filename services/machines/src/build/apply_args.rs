//! The callback arguments of the ACTION and native page records the commit wrote, for `apply`.
use super::*;
use dkrt_sdk::limits;

/// The callback arguments of the ACTION and native page records `lower` wrote, in record order (`apply` reads them through `take_args`).
pub struct ApplyArgs {
    pub click: [u32; 32],
    pub native: [u32; 8],
    /// the `dk_glyph` address of each PARAM record, in file order (0: none)
    pub glyph: [u32; limits::PARAM_ROWS],
    /// the display step of each PARAM record of the tune role, in file order (`tune_step`: eighths of a semitone for each unit of the value; 0: not a tune parameter)
    pub tune: [u8; limits::PARAM_ROWS],
    /// the bound of each PARAM record that is the lower of its pair, in file order: (the upper's file index + 1, 0: none; the gap in raw words)
    pub bound: [(u8, u16); limits::PARAM_ROWS],
}

pub fn apply_args(b: &Build, p: &Profile, plan: &Plan) -> ApplyArgs {
    let mut a = ApplyArgs {
        click: [0; 32],
        native: [0; 8],
        glyph: [0; limits::PARAM_ROWS],
        tune: [0; limits::PARAM_ROWS],
        bound: [(0, 0); limits::PARAM_ROWS],
    };
    let mut n = 0;
    let mut i = 0;
    while i < b.nparam {
        if b.params[i].click != 0 && plan.file[i] != u8::MAX {
            a.click[n % 32] = b.params[i].click_arg;
            n += 1;
        }
        i += 1;
    }
    let mut k = 0;
    while k < plan.nfile && k < limits::PARAM_ROWS {
        let q = &b.params[plan.of_file[k] as usize];
        a.glyph[k] = q.glyph;
        a.tune[k] = tune_step(q, p);
        // a partner that is not in the file (cannot happen: both parameters belong to the one machine) is no bound
        if q.bound != 0 && !q.bound_upper {
            let of = plan.file[q.bound as usize - 1];
            if of != u8::MAX {
                a.bound[k] = (of + 1, q.bound_gap);
            }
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
                a.native[n % 8] = g.arg;
                n += 1;
            }
            i += 1;
        }
        m += 1;
    }
    a
}
