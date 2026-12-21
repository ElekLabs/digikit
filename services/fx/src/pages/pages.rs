//! Apply and remove the pages of a module: rows, parameters and list entries.
use super::*;
use crate::dsp_rows::DspRows;
use crate::effects::{Effect, Effects, ModuleId, ModuleOwner, Routes};
use crate::image::*;
use crate::knobs::knob_glyphs;
use crate::knobs::*;
use crate::route::{routes_of, Route};
use crate::route_view;
use crate::sends::Sends;
use core::ptr::addr_of_mut;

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
    let first = iw(inf, w::P_FIRST) + (k * WORDS) as u32;
    let row = iw(inf, w::ROWS) + k as u32 * iw(inf, w::ROW_SIZE);
    // strings
    copy_text(s.tab[k].as_mut_ptr(), b.add(16), 8);
    copy_text(s.title[k].as_mut_ptr(), b.add(24), TEXT);
    let tab = dkrt_svc_rows::make_rep(s.rep_tab[k].as_mut_ptr(), s.tab[k].as_ptr(), false);
    let title = dkrt_svc_rows::make_rep(s.rep_title[k].as_mut_ptr(), s.title[k].as_ptr(), false);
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
            copy_text(s.name[wi].as_mut_ptr(), kr.add(20), TEXT);
            copy_text(s.short[wi].as_mut_ptr(), kr.add(20 + TEXT), 8);
            let pos = rd32(kr) as usize;
            let tpl = if rd32(kr.add(4)) == 1 {
                iw(inf, w::TPL_BIPOLAR)
            } else {
                iw(inf, w::TPL_PERCENT)
            };
            let d = raw_of(f32::from_bits(rd32(kr.add(16))), lo, hi);
            s.min[k][j] = lo.to_bits();
            s.span[k][j] = (hi - lo).to_bits();
            codes[pos] = first + j as u32;
            (first + j as u32, tpl, d)
        } else if j == WORDS - 1 {
            copy_text(s.name[wi].as_mut_ptr(), b"Mix\0".as_ptr(), 4);
            copy_text(s.short[wi].as_mut_ptr(), b"MIX\0".as_ptr(), 4);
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
        let r = write_knob_row(core, s, owner, k, j, code, tpl, idx, def_n);
        if r != OK {
            // the rows already leased for this effect go back: the failed apply leaves nothing of it (`remove` only finds an effect that has its owner, which is set below), and a retry
            // meets free rows
            give_back_knob_rows(core, s, owner, first, j);
            return r;
        }
        j += 1;
    }
    // the send cell, before anything of the effect is published: a refusal gives the knob rows back and leaves nothing of the effect (the loader undoes the rest of the load)
    let (allow, dflt) = routes_of(dsp.flags(k));
    let mut effect = Effect::new(
        module,
        ModuleId::of_name(core.module_name(owner)),
        Routes { allow, dflt },
    );
    let sent = sends.lease(core, k, &mut effect, s.tab[k].as_ptr());
    if sent != OK {
        give_back_knob_rows(core, s, owner, first, WORDS);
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
    s.nknob[k] = n as u8;
    let id = rd32(b.add(12));
    publish_row(core, inf, k, id);
    let live = kit(core, inf);
    // the effect that left this row comes back (a reload or a live load after an unload), and the live kit is the one it left, with no kit loaded or initialised since:
    // the row's values in the array are the user's, so they stay and the next tick sends them
    let back = live != 0
        && id != 0
        && s.parked_id[k] == id
        && s.parked_mod[k] == crate::effects::name_hash(core.module_name(owner))
        && s.parked_kit[k] == live
        && s.parked_hooks[k] == hook_runs()
        && core.rd16(live + iw(inf, w::ARRAY_OFF) + 2 * iw(inf, w::MARK_INDEX))
            == iw(inf, w::MARK_VALUE) as i32;
    s.parked_id[k] = 0;
    s.parked_mod[k] = 0;
    if live != 0 && !back {
        // a kit object is live already and holds nothing of this effect (the init hook ran before the effect was here): its defaults now
        seed_row(core, inf, k, live + iw(inf, w::ARRAY_OFF));
        mark(core, inf, live + iw(inf, w::ARRAY_OFF));
        s.seeds += 1;
    }
    dsp.set_mix(k, mix_value(rd32(b.add(4)) as i32 * 256));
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
    knob_glyphs::register(first, glyphs, n, RAW_MAX);
    OK
}

/// Give back the pages of module `module`: its effects leave their rows (which it still holds), out of the list first, then the rows back to the reserved state.
pub unsafe fn remove<C: CoreApi>(
    core: &C,
    effects: &mut Effects,
    sends: &mut Sends,
    module: ModuleOwner,
) {
    let inf = info(core);
    if inf.is_null() {
        return;
    }
    let s = fs();
    let mut gone = 0u32;
    for k in effects.of_module(module).iter() {
        if let Some(effect) = effects.effect(k) {
            s.parked_id[k] = s.id[k];
            s.parked_mod[k] = effect.id().hash();
            s.parked_kit[k] = kit(core, inf);
            s.parked_hooks[k] = hook_runs();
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
            // no glyph may point into the image of the module that left
            knob_glyphs::forget(iw(inf, w::P_FIRST) + (k * WORDS) as u32, WORDS);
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
            // the defaults go to 0 before the row's table is published: the kit hooks must not keep the defaults of the effect that left
            let mut j = 0;
            while j < WORDS {
                s.def[k][j] = 0;
                j += 1;
            }
            publish_row(core, inf, k, 0);
            j = 0;
            while j < WORDS {
                s.cur[k][j] = 0;
                s.def[k][j] = 0;
                s.dsp[k][j] = -1;
                s.want[k][j] = -1;
                j += 1;
            }
            s.nknob[k] = 0;
            fx_forget(core, k);
            sends.release(core, k);
            route_view::publish(core, effects);
        }
        k += 1;
    }
}

/// Hand the kit hooks of the effect pages the effect ID of row `k` (0: none) and its defaults. An effect's defaults go first and its ID after them, so a kit
/// load between the two stores cannot restore values against defaults that are not there yet; a row's ID goes to 0 first for the same reason.
unsafe fn publish_row<C: CoreApi>(core: &C, inf: *const u32, k: usize, id: u32) {
    let s = fs();
    let (ids, defs) = (iw(inf, w::IDS), iw(inf, w::DEFS));
    if id == 0 {
        core.wr_half(ids + 2 * k as u32, 0);
    }
    let mut j = 0;
    while j < WORDS {
        core.wr_half(defs + 2 * (k * WORDS + j) as u32, s.def[k][j] as u32);
        j += 1;
    }
    if id != 0 {
        core.wr_half(ids + 2 * k as u32, id);
    }
    s.id[k] = id;
}
