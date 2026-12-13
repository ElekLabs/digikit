//! The callback arguments of the ACTION and native page records the commit wrote, for `apply`.
use super::*;
use dkrt_sdk::limits;

/// The callback arguments of the ACTION and native page records `lower` wrote, in record order (`apply` reads them through `take_args`).
pub struct ApplyArgs {
    pub click: [u32; 32],
    pub native: [u32; 8],
    /// the `dk_glyph` address of each PARAM record, in file order (0: none)
    pub glyph: [u32; limits::PARAM_ROWS],
    /// the declared range (raw) of each PARAM record that is lowered onto the device's stock TUNE slot, in file order: a module reads it in its own units (`tune_scale`)
    pub tune: [Option<(i32, i32)>; limits::PARAM_ROWS],
}

pub fn apply_args(b: &Build, p: &Profile, plan: &Plan) -> ApplyArgs {
    let mut a = ApplyArgs {
        click: [0; 32],
        native: [0; 8],
        glyph: [0; limits::PARAM_ROWS],
        tune: [None; limits::PARAM_ROWS],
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
        if on_tune_slot(q, p) {
            a.tune[k] = Some((q.min, q.max));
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
