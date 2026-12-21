//! Lease the parameter rows of an effect in the platform table, and give them back.
use super::knob_glyphs;
use super::{raw_of, Knobs};
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::OK;
use dkrt_svc_rows::copy_text;

impl Knobs {
    /// The parameter rows of the effect record `b` for effect row `k` of module `owner`: the texts, the ranges and the defaults of its knobs and MIX, one row of the table for each, leased
    /// to the module. The nine codes of the page row (0 where no knob stands) on success; a refusal gives back the rows already written, so the same effect can be tried again.
    ///
    /// # Safety
    /// `b` is a validated EFFECT record; `inf` is the bound table.
    pub unsafe fn lease<C: CoreApi>(
        &mut self,
        core: &C,
        owner: u8,
        k: usize,
        b: *const u8,
    ) -> Result<[u32; 9], i32> {
        let inf = info(core);
        let n = rd32(b.add(8)) as usize;
        let first = iw(inf, w::P_FIRST) + (k * WORDS) as u32;
        // the page's nine codes: 0 where no knob stands
        let mut codes = [0u32; 9];
        let mut j = 0;
        while j < WORDS {
            let wi = k * WORDS + j;
            let (code, tpl, def_n) = if j < n {
                let kr = b.add(KNOB_AT + j * KNOB_REC);
                let (lo, hi) = (
                    f32::from_bits(rd32(kr.add(8))),
                    f32::from_bits(rd32(kr.add(12))),
                );
                copy_text(self.name[wi].as_mut_ptr(), kr.add(20), TEXT);
                copy_text(self.short[wi].as_mut_ptr(), kr.add(20 + TEXT), 8);
                let pos = rd32(kr) as usize;
                let tpl = if rd32(kr.add(4)) == 1 {
                    iw(inf, w::TPL_BIPOLAR)
                } else {
                    iw(inf, w::TPL_PERCENT)
                };
                let d = raw_of(f32::from_bits(rd32(kr.add(16))), lo, hi);
                self.min[k][j] = lo.to_bits();
                self.span[k][j] = (hi - lo).to_bits();
                codes[pos] = first + j as u32;
                (first + j as u32, tpl, d)
            } else if j == WORDS - 1 {
                copy_text(self.name[wi].as_mut_ptr(), b"Mix\0".as_ptr(), 4);
                copy_text(self.short[wi].as_mut_ptr(), b"MIX\0".as_ptr(), 4);
                codes[8] = first + j as u32;
                (
                    first + j as u32,
                    iw(inf, w::TPL_MIX),
                    rd32(b.add(4)) as i32 * 256,
                )
            } else {
                j += 1;
                continue; // a word without a knob
            };
            let idx = value_index(inf, k, j);
            let r = self.write_knob_row(core, owner, k, j, code, tpl, idx, def_n);
            if r != OK {
                // the rows already leased for this effect go back: the failed lease leaves nothing of it, and a retry meets free rows
                self.give_back_rows(core, owner, first, j);
                return Err(r);
            }
            j += 1;
        }
        Ok(codes)
    }

    /// The parameter row of word `j` of effect row `k` (the code is the row's), and the record's default as the value in force, in the kit and in the DSP row.
    pub(crate) unsafe fn write_knob_row<C: CoreApi>(
        &mut self,
        c: &C,
        owner: u8,
        k: usize,
        j: usize,
        code: u32,
        tpl: u32,
        idx: u32,
        def_n: i32,
    ) -> i32 {
        let wi = k * WORDS + j;
        let inf = dkrt_svc_rows::rows_info(c);
        // an image with no registry has no row to write (a host test of the values only)
        if !inf.is_null() {
            let (name, short) = (
                self.name[wi].as_ptr() as u32,
                self.short[wi].as_ptr() as u32,
            );
            let (min, max, def) = (0, RAW_MAX as u32, def_n as u32);
            // the table row (with the registry row of core/rows as its second column, published last); the row is the effect's and is leased to its module
            let row =
                dkrt_svc_rows::lower_fx_param_row(c, inf, tpl, idx, min, max, def, name, short);
            if let Err(e) = self.rows.add_at(c, code, owner, code, &row) {
                return e;
            }
        }
        self.cur[k][j] = def_n;
        self.def[k][j] = def_n;
        self.dsp[k][j] = def_n; // the DSP row gets the record's defaults (p words) and the mix below
        self.want[k][j] = def_n;
        OK
    }

    /// Gives back the knob rows `first .. first + n` that `owner` leased (the rows a lease that failed part way had written): a row of another consumer, or a free one, stays as it
    /// is.
    pub(crate) unsafe fn give_back_rows<C: CoreApi>(
        &mut self,
        c: &C,
        owner: u8,
        first: u32,
        n: usize,
    ) {
        let mut done = 0;
        while done < n {
            let at = first + done as u32;
            if self.rows.consumer(c, at) == owner {
                let _ = self.rows.release(c, at);
            }
            done += 1;
        }
    }

    /// The rows of effect row `k`'s lease go back (a load that failed after the lease).
    pub unsafe fn give_back<C: CoreApi>(&mut self, core: &C, owner: u8, k: usize) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        self.give_back_rows(core, owner, iw(inf, w::P_FIRST) + (k * WORDS) as u32, WORDS);
    }

    /// Give the knobs `0..n` of effect row `k` the glyphs in `glyphs` (knob `j` is code `first + j`; 0: stock).
    pub unsafe fn register_glyphs<C: CoreApi>(&self, core: &C, k: usize, glyphs: &[u32], n: usize) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        knob_glyphs::register(iw(inf, w::P_FIRST) + (k * WORDS) as u32, glyphs, n, RAW_MAX);
    }
}
