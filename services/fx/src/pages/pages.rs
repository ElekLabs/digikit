//! Apply and remove the pages of a module: rows, parameters and list entries.
use super::*;
use crate::dsp_rows::DspRows;
use crate::effects::{Effect, Effects, ModuleId, ModuleOwner, Routes};
use crate::image::*;
use crate::knobs::Knobs;
use crate::route::{routes_of, Route};
use crate::route_view;
use crate::sends::Sends;
use core::ptr::addr_of_mut;
use dkrt_svc_rows::copy_text;

use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::{iw, rd32};
use dkrt_sdk::*;

/// Fill the page, the parameter rows and the list for the EFFECT record at `b` of module `module`, and place its effect in the row the DSP part claimed for it (`Effects::place`); the page
/// and parameter rows belong to that row's number. `glyphs` are the `dk_glyph`s the effect gave its knobs (`dk_fx_param_set_glyph`; 0: stock).
pub unsafe fn apply<C: CoreApi>(
    core: &C,
    effects: &mut Effects,
    dsp: &mut DspRows,
    sends: &mut Sends,
    knobs: &mut Knobs,
    module: ModuleOwner,
    b: *const u8,
    glyphs: &[u32],
) -> i32 {
    let inf = info(core);
    if inf.is_null() {
        return E_NO_REGISTRY;
    }
    let s = fs();
    let owner = module.byte();
    let Some(k) = effects.of_module(module).nth(rd32(b) as usize) else {
        return E_FORMAT; // no such effect in the module's DSP section
    };
    if k >= iw(inf, w::PAGES) as usize
        || k >= MAX_FX
        || (iw(inf, w::VALUES_N) as usize) < (k + 1) * WORDS
    {
        return E_PAGE_FULL;
    }
    if effects.is_loaded(k) {
        return E_PAGE_FULL;
    }
    let n = rd32(b.add(8)) as usize;
    let row = iw(inf, w::ROWS) + k as u32 * iw(inf, w::ROW_SIZE);
    // strings
    copy_text(s.tab[k].as_mut_ptr(), b.add(16), 8);
    copy_text(s.title[k].as_mut_ptr(), b.add(24), TEXT);
    let tab = dkrt_svc_rows::make_rep(s.rep_tab[k].as_mut_ptr(), s.tab[k].as_ptr(), false);
    let title = dkrt_svc_rows::make_rep(s.rep_title[k].as_mut_ptr(), s.title[k].as_ptr(), false);
    // the knobs' parameter rows: a failed lease leaves nothing of the effect, and a retry meets free rows
    let codes = match knobs.lease(core, owner, k, b) {
        Ok(codes) => codes,
        Err(refused) => return refused,
    };
    // the send cell, before anything of the effect is published: a refusal gives the knob rows back and leaves nothing of the effect (the loader undoes the rest of the load)
    let (allow, dflt) = routes_of(dsp.flags(k));
    let mut effect = Effect::new(
        module,
        ModuleId::of_name(core.module_name(owner)),
        Routes { allow, dflt },
    );
    let sent = sends.lease(core, k, &mut effect, s.tab[k].as_ptr());
    if sent != OK {
        knobs.give_back(core, owner, k);
        return sent;
    }
    // from here nothing can fail: the route and amounts go to the DSP row, the effect takes its row
    dsp.set_route(
        k,
        u32::from(effect.route() == Route::Send),
        sends.amounts(k),
    );
    let placed = effects.place(k, effect);
    debug_assert!(placed, "the row is claimed by the module and not loaded");
    knobs.seed(core, owner, k, b);
    dsp.set_mix(k, knobs.mix_word(k));
    // the page row: codes, then the strings; the owner and the list publish it
    let mut c = 0;
    while c < 9 {
        core.wr(row + 8 + 4 * c as u32, codes[c]);
        c += 1;
    }
    core.wr(row, tab);
    core.wr(row + 4, title);
    rebuild_list(core, inf, effects);
    route_view::publish(core, effects);
    knobs.register_glyphs(core, k, glyphs, n);
    OK
}

/// Give back the pages of module `module`: its effects leave their rows (which it still holds), out of the list first, then the rows back to the reserved state.
pub unsafe fn remove<C: CoreApi>(
    core: &C,
    effects: &mut Effects,
    sends: &mut Sends,
    knobs: &mut Knobs,
    module: ModuleOwner,
) {
    let inf = info(core);
    if inf.is_null() {
        return;
    }
    let mut gone = 0u32;
    for k in effects.of_module(module).iter() {
        if let Some(effect) = effects.effect(k) {
            knobs.park(core, k, effect.id().hash());
            effects.unload(k);
            gone |= 1 << k;
        }
    }
    if gone == 0 {
        return;
    }
    rebuild_list(core, inf, effects);
    let mut k = 0;
    while k < MAX_FX {
        if gone & (1 << k) != 0 {
            let row = iw(inf, w::ROWS) + k as u32 * iw(inf, w::ROW_SIZE);
            let mut c = 0;
            while c < 9 {
                core.wr(row + 8 + 4 * c as u32, 0);
                c += 1;
            }
            // name and title: the empty string, so no word of the row points to the state of the effect that left
            let empty = dkrt_svc_rows::make_rep(
                addr_of_mut!(DKRT_FXP_EMPTY) as *mut u8,
                b"\0".as_ptr(),
                false,
            );
            core.wr(row, empty);
            core.wr(row + 4, empty);
            knobs.release(core, k);
            fx_forget(core, k);
            sends.release(core, k);
            route_view::publish(core, effects);
        }
        k += 1;
    }
}

/// Pages in use and the pages the image reserved (for CAPACITY-like reports and tests): (reserved, used).
pub unsafe fn counts<C: CoreApi>(core: &C, effects: &Effects) -> (u32, u32) {
    let inf = info(core);
    if inf.is_null() {
        return (0, 0);
    }
    let used = effects
        .iter()
        .filter(|(_, row)| row.effect().is_some())
        .count() as u32;
    (iw(inf, w::PAGES), used)
}
