//! The checks of the DSP section and of the effect table against the module records.
use super::*;
use dkheader::fx;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::Job;
use dkrt_abi::dsp::*;
use dkrt_abi::mem::{iw, rd32};
use dkrt_abi::provider::Status;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::service::TableFault;
use dkrt_sdk::*;

pub(crate) unsafe fn area_bytes<C: CoreApi>(core: &C) -> u32 {
    let t = dyndsp(core);
    if t.is_null() {
        0
    } else {
        iw(t, I_AREA_BYTES)
    }
}

/// DSP section, effect records: the count and the table inside the section, entries and descriptor inside the image, the descriptor says what the record says.
/// The state of each effect (rounded to 8) is added to `job.state_bytes`.
pub(crate) unsafe fn check_sections<C: CoreApi>(
    core: &C,
    sec: &DspSec,
    job: &mut Job,
) -> Result<(), Status> {
    let (s, fx_off, nfx, image_size, image_off) =
        (sec.s, sec.fx_off, sec.nfx, sec.image_size, sec.image_off);
    if nfx as usize > MAX_FX || !in_sec(fx_off, nfx * FX_REC, sec.size) {
        return Err(E_DSP_FORMAT);
    }
    let mut i = 0;
    while i < nfx {
        let e = s.add((fx_off + FX_REC * i) as usize);
        let (process, desc, state, np) = (
            rd32(e.add(FX_PROCESS as usize)),
            rd32(e.add(FX_DESC as usize)),
            rd32(e.add(FX_STATE as usize)),
            rd32(e.add(FX_NPARAMS as usize)),
        );
        if process >= image_size
            || process & 1 != 0
            || desc & 3 != 0
            || !in_sec(desc, FX_DESC_BYTES, image_size)
            || state & 3 != 0
            || state > area_bytes(core)
            || np > FX_MAX_PARAMS
        {
            return Err(E_DSP_FORMAT);
        }
        // the routes: send allowed (bit 0), master not allowed (bit 1), default send (bit 2); the default must be an allowed route (0 is a record before the routes)
        let fl = rd32(e.add(FX_FLAGS as usize));
        if fl & !7 != 0 || (fl & 6 != 0 && fl & 1 == 0) || (fl & 2 != 0 && fl & 4 == 0) {
            return Err(E_DSP_FORMAT);
        }
        let dd = s.add((image_off + desc) as usize);
        if rd32le(dd.add(fx::DK_FX_DESC_MAGIC as usize)) != FX_DESC_MAGIC
            || rd32le(dd.add(fx::DK_FX_DESC_CONTRACT as usize)) != fx::DK_FX_V1
            || rd32le(dd.add(fx::DK_FX_DESC_N_PARAMS as usize)) != np
            || rd32le(dd.add(fx::DK_FX_DESC_STATE_BYTES as usize)) != state
        {
            return Err(E_DSP_FORMAT);
        }
        job.state_bytes += (state + 7) & !7;
        i += 1;
    }
    job.accepted += nfx;
    Ok(())
}

/// The effect rows (below the image's limit) that the module being reloaded owns (`CoreApi::live_op`: its record + 1; 0 when no live job runs).
pub(crate) unsafe fn own_rows<C: CoreApi>(core: &C) -> u32 {
    let (d, op, limit) = (frows(), core.live_op() as u8, fx_free_rows(core));
    let mut n = 0;
    let mut k = 0;
    while op != 0 && k < MAX_FX {
        if d.fx_owner[k] == op && (k as u32) < limit {
            n += 1;
        }
        k += 1;
    }
    n
}

/// DSP section: the image must have the chain's table, and a free row for each record.
pub(crate) unsafe fn check_rows<C: CoreApi>(core: &C, sec: &DspSec) -> Result<(), Status> {
    let nfx = sec.nfx;
    let d = frows();
    // effect rows: the image must have the chain's table, and a free row for each record
    if nfx > 0 {
        if dynfx(core).is_null() {
            return Err(E_NO_DSP);
        }
        // the module being reloaded (`CoreApi::live_op`) still owns its rows at the check: the teardown that comes before the load frees them, so they count as free
        let free = capacity::free_rows(&d.fx_owner, fx_free_rows(core)) + own_rows(core);
        let r = capacity::dsp_rows(nfx, free);
        if r != OK {
            return Err(r);
        }
    }
    Ok(())
}

/// Bytes of a row of the effect table, as the DSP reports a row (its byte offset in the table).
pub(crate) const ROW_BYTES: u32 = FX_ROW_WORDS * 4;

/// The effect table against the module records (`Describe::table_check`): an owned row belongs to a used record whose `mod_fx` has its bit, and every bit of `mod_fx` is
/// a row the record owns and the record is used. The mismatch is in `out` as (record, `0x400 | row`, the row's owner).
pub(crate) unsafe fn table_check(used: &RecordMask, out: &mut TableFault) -> u32 {
    let r = frows();
    let mut k = 0;
    while k < MAX_FX {
        let o = r.fx_owner[k];
        if o != 0
            && (o as usize > dkrt_abi::REC_CEIL
                || !used.contains(o as usize - 1)
                || r.mod_fx[o as usize - 1] & (1 << k) == 0)
        {
            let m = if (o as usize) <= dkrt_abi::REC_CEIL {
                o as u32 - 1
            } else {
                0
            };
            *out = TableFault {
                module: m,
                a: 0x400 | k as u32,
                b: o as u32,
            };
            return 1;
        }
        k += 1;
    }
    let mut i = 0;
    while i < dkrt_abi::REC_CEIL {
        k = 0;
        while k < 32 {
            if r.mod_fx[i] & (1 << k) != 0
                && (k >= MAX_FX || !used.contains(i) || r.fx_owner[k] != i as u8 + 1)
            {
                let o = if k < MAX_FX {
                    r.fx_owner[k] as u32
                } else {
                    0xff
                };
                *out = TableFault {
                    module: i as u32,
                    a: 0x400 | k as u32,
                    b: o,
                };
                return 2;
            }
            k += 1;
        }
        i += 1;
    }
    0
}
