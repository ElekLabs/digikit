//! Parameter glyphs over the firmware: the knob method of the Fx class. The service's patch (`cf.page.hook.fx_param_set.knob`) gives the vtable word of `ParameterSet` slot 24 of the
//! class that the effect knobs of core/fx reach (the Fx class) the address of `dks_knob`; the cell paint's call (docs/findings/189) then lands here with `(this, code, value, fd, value2, bitmap, x, y+7)`. A code
//! with a glyph of its own is drawn, every other code (the knobs of other modules) takes the stock knob function. The drawing is `dkrt-svc-bitmap::glyph`, shared with the machines service.
//! The glyph is read from the table of the effect pages (`dkrt_svc_fx::fxpage::glyph_entry`).
use dkrt_svc_bitmap::glyph::{knob, BlitFn, KnobCall, StockKnobFn};
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;

/// The stock blit (`cf.draw.fn.blit`) and the stock knob function (`cf.page.fn.param_set_knob`). A host build has no firmware.
#[cfg(target_arch = "m68k")]
const FIRMWARE: (BlitFn, StockKnobFn) = (dkfw::draw::blit, dkfw::page::param_set_knob);
#[cfg(not(target_arch = "m68k"))]
const FIRMWARE: (BlitFn, StockKnobFn) = (host_blit, host_stock);
#[cfg(not(target_arch = "m68k"))]
unsafe extern "C" fn host_blit(_: *mut u8, _: *mut u8, _: i32, _: i32, _: u8) {}
#[cfg(not(target_arch = "m68k"))]
unsafe extern "C" fn host_stock(
    _: *mut u8,
    _: u32,
    _: i32,
    _: u32,
    _: i32,
    _: *mut u8,
    _: i32,
    _: i32,
) {
}

/// The knob method of the Fx class.
///
/// # Safety
/// Called by the firmware's cell paint with its own arguments.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn dks_knob(
    this: *mut u8,
    code: u32,
    value: i32,
    fd: u32,
    value2: i32,
    bitmap: *mut u8,
    x: i32,
    y: i32,
) {
    // SAFETY: the entry is the glyph of a loaded effect: `remove` clears it with the page, so its image is still there
    let entry = dkrt_svc_fx::fxpage::glyph_entry(code);
    knob(
        KnobCall {
            this,
            code,
            value,
            fd,
            value2,
            bitmap,
            x,
            y,
        },
        entry,
        FIRMWARE.0,
        FIRMWARE.1,
    )
}

/// The value of the patch: the address of `dks_knob`.
pub fn knob_word(_: &Fx) -> u32 {
    DevAddr::of_code(dks_knob as *const ()).get()
}
