//! The effect table of the image (`dynfx_info`, `dyndsp_info`) through the core: its words and the link slots of a row. Nothing here keeps state; every part may read it.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::*;
use dkrt_abi::link::Slot;
use dkrt_abi::mem::iw;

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
