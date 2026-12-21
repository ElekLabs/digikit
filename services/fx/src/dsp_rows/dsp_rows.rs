//! The effect rows of the chain: their owners, the rows' declared words, one-word writes and the claim and clearing of a module's rows.
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::*;
use dkrt_abi::link::{Owner, Sequence, Slot};
use dkrt_abi::mem::{iw, rd32};
use dkrt_abi::service::Claim;

pub(crate) const DYNFX_NAME: &str = "dynfx_info";
pub(crate) const DYNDSP_NAME: &str = "dyndsp_info";

/// The words of `dynfx_info` (the effect chain's table, from the image's info table); null without it, and when it is for another device or has another row size than
/// this service knows.
pub unsafe fn dynfx<C: CoreApi>(core: &C) -> *const u32 {
    let t = core.info(dkheader::name_hash(DYNFX_NAME));
    if t.is_null()
        || iw(t, F_MAGIC) != FX_INFO_MAGIC
        || iw(t, F_DEVICE) != core.device_id()
        || iw(t, F_WORDS) != FX_ROW_WORDS
    {
        return core::ptr::null();
    }
    t
}

/// The words of `dyndsp_info` (the DSP area), for the bounds of an effect's state; null without it.
pub(crate) unsafe fn dyndsp<C: CoreApi>(core: &C) -> *const u32 {
    let t = core.info(dkheader::name_hash(DYNDSP_NAME));
    if t.is_null() || iw(t, I_MAGIC) != INFO_MAGIC {
        return core::ptr::null();
    }
    t
}

/// Word `k` of `dynfx_info`.
pub(crate) unsafe fn fxiw<C: CoreApi>(core: &C, k: usize) -> u32 {
    iw(dynfx(core), k)
}

/// Effect rows the image reserves for run-time effects (0 without `core/dynfx`).
pub unsafe fn fx_free_rows<C: CoreApi>(core: &C) -> u32 {
    if dynfx(core).is_null() {
        0
    } else {
        fxiw(core, F_FREE).min(MAX_FX as u32)
    }
}

/// Effect rows in use (claimed by a module that is loaded or loading), for CAPACITY.
pub unsafe fn fx_used<C: CoreApi>(_core: &C) -> u32 {
    let d = frows();
    let mut used = 0;
    let mut k = 0;
    while k < MAX_FX {
        if d.fx_owner[k] != 0 {
            used += 1;
        }
        k += 1;
    }
    used
}

/// The module record + 1 that owns effect row `k` (0: free) and the row's index in the chain's table (the registry `fx`), for the effect pages.
pub unsafe fn fx_owner_of<C: CoreApi>(_core: &C, k: usize) -> u8 {
    if k < MAX_FX {
        frows().fx_owner[k]
    } else {
        0
    }
}

/// The effect row (0 ..) that module record `owner - 1` claimed for its `ordinal`-th effect record (rows are claimed in record order, lowest first).
pub unsafe fn fx_row_of<C: CoreApi>(_core: &C, owner: u8, ordinal: u32) -> Option<usize> {
    let d = frows();
    let mut seen = 0;
    let mut k = 0;
    while k < MAX_FX {
        if d.fx_owner[k] == owner {
            if seen == ordinal {
                return Some(k);
            }
            seen += 1;
        }
        k += 1;
    }
    None
}

/// What `init` declared for effect record `ordinal` of module `rec`: its route flags (`Some`) and the defaults of the words p0 to p7 (`Some`).
pub unsafe fn fx_set_declared<C: CoreApi>(
    core: &C,
    rec: usize,
    ordinal: u32,
    flags: Option<u32>,
    par: Option<[u32; 8]>,
) -> bool {
    match fx_row_of(core, rec as u8 + 1, ordinal) {
        Some(k) => {
            let d = frows();
            if let Some(f) = flags {
                d.fx_flags[k] = f;
            }
            if let Some(p) = par {
                d.fx_par[k] = p;
            }
            true
        }
        None => false,
    }
}

/// The flags word of the record that effect row `k` was claimed for (`FXF_SEND`, `FXF_NOMASTER`, `FXF_DEFAULT_SEND`; 0 for a free row).
pub unsafe fn fx_flags_of<C: CoreApi>(_core: &C, k: usize) -> u32 {
    if k < MAX_FX {
        frows().fx_flags[k]
    } else {
        0
    }
}

/// Set the MIX word an effect row publishes (before its rows go out) and the defaults of its parameter words are the record's.
pub unsafe fn fx_set_mix<C: CoreApi>(_core: &C, k: usize, bits: u32) {
    if k < MAX_FX {
        frows().fx_mix[k] = bits;
    }
}

/// Set the route and the four amount words an effect row publishes (before its rows go out; `sends::apply` does it from the settings).
pub unsafe fn fx_set_route<C: CoreApi>(_core: &C, k: usize, route: u32, amt: [u32; 4]) {
    if k < MAX_FX {
        let d = frows();
        d.fx_route[k] = route;
        d.fx_amt[k] = amt;
    }
}

/// An effect row whose words are in the DSP: claimed, published and no load in progress, so a live value can be set.
pub unsafe fn fx_live<C: CoreApi>(core: &C, k: usize) -> bool {
    let (d, r) = (core.dsp(), frows());
    k < MAX_FX && r.fx_owner[k] != 0 && r.fx_pub[k] != 0 && d.phase == PH_IDLE && d.nwait == 0
}

/// The link slot of word `w` of effect row `k` (window 2); `None` without the effect table.
pub unsafe fn fx_slot<C: CoreApi>(c: &C, k: usize, w: u32) -> Option<Slot> {
    let inf = dynfx(c);
    if inf.is_null() {
        return None;
    }
    Some(Slot::new(
        WIN_FX,
        FX_ROW_WORDS * (iw(inf, F_FIRST) + k as u32) + w,
    ))
}

/// Drop the live values of effect row `k` (its module is gone): the link sends nothing more to the row.
pub unsafe fn fx_forget<C: CoreApi>(c: &C, k: usize) {
    if let Some(s) = fx_slot(c, k, 0) {
        c.link_forget(WIN_FX, s.word, FX_ROW_WORDS);
    }
}

/// The module record (index) that owns row `r` of the effect table (the registry `fx`), for an effect fault.
pub unsafe fn module_of_fx_table_row<C: CoreApi>(core: &C, r: u32) -> Option<usize> {
    if dynfx(core).is_null() {
        return None;
    }
    let first = fxiw(core, F_FIRST);
    if r < first || ((r - first) as usize) >= MAX_FX {
        return None;
    }
    let owner = frows().fx_owner[(r - first) as usize];
    if owner == 0 {
        None
    } else {
        Some(owner as usize - 1)
    }
}

/// Free the effect rows module record `rec` published: the pc first, so the chain skips the row at once; then the adapter's words (`was`, `dis`, the fault
/// window and its count) back to 0, so the next effect on the row starts clean.
pub(crate) unsafe fn clear_fx_rows<C: CoreApi>(core: &C, rec: usize) -> bool {
    let d = frows();
    if dynfx(core).is_null() {
        // Missing info is harmless only when no owned row was published.
        let mut k = 0;
        while k < MAX_FX {
            if d.fx_owner[k] == rec as u8 + 1 && d.fx_pub[k] != 0 {
                return false;
            }
            k += 1;
        }
        return true;
    }
    let first = fxiw(core, F_FIRST);
    let mut k = 0;
    while k < MAX_FX {
        if d.fx_owner[k] == rec as u8 + 1 && d.fx_pub[k] != 0 {
            let at = FX_ROW_WORDS * (first + k as u32);
            // one sequence per row: the pc first, so the chain skips the row at once, then the rest; the next effect on the row starts on the master route with
            // no amounts (finding 62)
            let mut seq = Sequence::new();
            seq.push(WIN_FX, at + FXW_PC, FX_FREE_PC);
            seq.push(WIN_FX, at + FXW_ROUTE, 0);
            let mut w = 0;
            while w < 4 {
                seq.push(WIN_FX, at + FXW_AMT0 + w, 0);
                w += 1;
            }
            seq.push(WIN_FX, at + FXW_WAS, 0);
            seq.push(WIN_FX, at + FXW_MIX, MIX_ONE);
            seq.push(WIN_FX, at + FXW_DIS, 0);
            seq.push(WIN_FX, at + FXW_WSTART, 0);
            seq.push(WIN_FX, at + FXW_WCOUNT, 0);
            fx_forget(core, k); // no live value may reach the row after its clear
            if !core.link_run(Owner::Core, &seq) {
                return false;
            }
            d.fx_pub[k] = 0;
        }
        k += 1;
    }
    true
}

pub(crate) unsafe fn claim<C: CoreApi>(core: &C, c: &mut Claim) {
    let (rec, job, base) = (c.rec, c.job, c.base);
    let d = frows();
    let mut state_at = c.state_at;
    let mut fclaimed = 0u32;
    let mut f = 0;
    let mut frow = 0;
    while f < job.nfx as usize {
        while frow < MAX_FX && (d.fx_owner[frow] != 0 || (frow as u32) >= fx_free_rows(core)) {
            frow += 1;
        }
        let e = job.fxs.add(FX_REC as usize * f);
        d.fx_pc[frow] = L2_SW_BASE + (base + rd32(e.add(FX_PROCESS as usize)) - L2_BYTE_BASE) / 2;
        d.fx_desc[frow] = base + rd32(e.add(FX_DESC as usize));
        d.fx_state[frow] = base + state_at;
        state_at += (rd32(e.add(FX_STATE as usize)) + 7) & !7;
        let mut k = 0;
        while k < 8 {
            d.fx_par[frow][k] = rd32(e.add(FX_PARAMS as usize + 4 * k));
            k += 1;
        }
        d.fx_mix[frow] = MIX_ONE;
        d.fx_route[frow] = 0;
        d.fx_amt[frow] = [0; 4];
        d.fx_flags[frow] = rd32(e.add(FX_FLAGS as usize));
        d.fx_owner[frow] = rec as u8 + 1;
        d.fx_pub[frow] = 0;
        fclaimed |= 1 << frow;
        frow += 1;
        f += 1;
    }
    c.state_at = state_at;
    d.mod_fx[rec] = fclaimed;
}

/// Give back the effect rows module record `rec` claimed.
pub(crate) unsafe fn release<C: CoreApi>(_core: &C, rec: usize) {
    let d = frows();
    let mut k = 0;
    while k < MAX_FX {
        if d.fx_owner[k] == rec as u8 + 1 {
            d.fx_owner[k] = 0;
            d.fx_pub[k] = 0;
            d.fx_pc[k] = 0;
            d.fx_desc[k] = 0;
            d.fx_state[k] = 0;
            d.fx_par[k] = [0; 8];
            d.fx_mix[k] = MIX_ONE;
            d.fx_route[k] = 0;
            d.fx_amt[k] = [0; 4];
            d.fx_flags[k] = 0;
        }
        k += 1;
    }
    d.mod_fx[rec] = 0;
}
