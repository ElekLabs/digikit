//! The parameter row of a knob in the platform table, and giving the rows of a failed load back.
use crate::image::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::OK;

/// The parameter row of word `j` of effect row `k` (the code is the row's), and the record's default as the value in force, in the kit and in the DSP row.
pub(crate) unsafe fn write_knob_row<C: CoreApi>(
    c: &C,
    s: &mut FxpState,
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
        let (name, short) = (s.name[wi].as_ptr() as u32, s.short[wi].as_ptr() as u32);
        let (min, max, def) = (0, RAW_MAX as u32, def_n as u32);
        // the table row (with the registry row of core/rows as its second column, published last); the row is the effect's and is leased to its module
        let row = dkrt_svc_rows::lower_fx_param_row(c, inf, tpl, idx, min, max, def, name, short);
        if let Err(e) = s.knob_rows.add_at(c, code, owner, code, &row) {
            return e;
        }
    }
    s.cur[k][j] = def_n;
    s.def[k][j] = def_n;
    s.dsp[k][j] = def_n; // the DSP row gets the record's defaults (p words) and the mix below
    s.want[k][j] = def_n;
    OK
}

/// Gives back the knob rows `first .. first + n` that `owner` leased (the rows an apply that failed part way had written): a row of another consumer, or a free one, stays as it is.
pub(crate) unsafe fn give_back_knob_rows<C: CoreApi>(
    c: &C,
    s: &mut FxpState,
    owner: u8,
    first: u32,
    n: usize,
) {
    let mut done = 0;
    while done < n {
        let at = first + done as u32;
        if s.knob_rows.consumer(c, at) == owner {
            let _ = s.knob_rows.release(c, at);
        }
        done += 1;
    }
}
