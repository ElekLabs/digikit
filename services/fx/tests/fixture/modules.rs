//! The example modules of fx: the builder calls of their `init` (`build`), their keys and the `Module` that the suite and the own tests load.
use dkrt_abi::keys::KeysCopy;
use dkrt_sdk::records::{KIND_EFFECT, SERVICE_EFFECT};
use dkrt_svc_fx::declared::{ROUTE_MASTER, ROUTE_SEND};
use dkrt_svc_fx::fx::Fx;
use dkrt_test_support::contract::{Dsp, Init, Module};
use dkrt_test_support::{subject, FakeCore};
/// The builder calls of a module's `init`, on the owner that the suite's driver started.
pub mod build {
    use super::*;

    pub unsafe fn add_fx(
        core: &FakeCore,
        ctx: *mut u8,
        index: u32,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        subject::<Fx, _>(|fx| fx.builder().add_fx(core, ctx, index, name, short))
    }

    pub unsafe fn fx_add_page(
        core: &FakeCore,
        f: *mut u8,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        subject::<Fx, _>(|fx| fx.builder().fx_add_page(core, f, name, short))
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn page_add_fx_param(
        core: &FakeCore,
        p: *mut u8,
        name: *const u8,
        short: *const u8,
        kind: u32,
        min: f32,
        max: f32,
        def: f32,
    ) -> *mut u8 {
        subject::<Fx, _>(|fx| {
            fx.builder()
                .page_add_fx_param(core, p, name, short, kind, min, max, def)
        })
    }

    pub fn param_glyph(core: &FakeCore, p: *mut u8, glyph: u32) {
        subject::<Fx, _>(|fx| fx.builder().param_glyph(core, p, glyph))
    }

    pub fn fx_routes(core: &FakeCore, f: *mut u8, allowed: u32, def: u32) {
        subject::<Fx, _>(|fx| fx.builder().fx_routes(core, f, allowed, def))
    }

    pub fn fx_mix(core: &FakeCore, f: *mut u8, def: u32) {
        subject::<Fx, _>(|fx| fx.builder().fx_mix(core, f, def))
    }
}

/// The effect ids of the keys tables of the two modules (what `DK_FX_ID_GAIN` is the index of).
pub const ID_A: u32 = 0x0000_1001;
pub const ID_B: u32 = 0x0000_1002;

/// The first of the four effect ids of the module that is refused while its records apply.
pub const ID_L1: u32 = 0x0000_1003;
pub const DK_PERCENT: u32 = 1;

pub fn c(s: &'static [u8]) -> *const u8 {
    assert_eq!(s.last(), Some(&0));
    s.as_ptr()
}

/// `tests/fixtures/modules/dyn-fx-gain/src/module.c`: the effect `gain` (index 0), its page and the GAIN knob, default 0.5; the effect runs on the master.
pub fn dyn_fx_gain(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain\0"), c(b"GAN\0"));
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain\0"), c(b"GAN\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.5,
        );
    }
}

/// `tests/fixtures/modules/dyn-fx-gain-b/src/module.c`: the same effect with MIX 64 and the default 0.25.
pub fn dyn_fx_gain_b(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain B\0"), c(b"GNB\0"));
        build::fx_mix(i.core, fx, 64);
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain B\0"), c(b"GNB\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.25,
        );
    }
}

/// `dyn_fx_gain` that may also run on the send bus and defaults to it: its load takes a DSP row, its knob rows and a send cell, which are the pools of the service.
pub fn dyn_fx_gain_send(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain\0"), c(b"GAN\0"));
        build::fx_routes(i.core, fx, ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND);
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain\0"), c(b"GAN\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.5,
        );
    }
}

/// `dyn_fx_gain_b` with the send route as well.
pub fn dyn_fx_gain_b_send(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain B\0"), c(b"GNB\0"));
        build::fx_mix(i.core, fx, 64);
        build::fx_routes(i.core, fx, ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND);
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain B\0"), c(b"GNB\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.25,
        );
    }
}

/// The effect of `a` for another module key set: the key of `a`, other names, MIX, default and routes (master and send, default send), so the send cells and the
/// page of the effect hold other words.
pub fn fx_alt(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Alt Gain\0"), c(b"ALT\0"));
        build::fx_mix(i.core, fx, 32);
        build::fx_routes(i.core, fx, ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND);
        let p = build::fx_add_page(i.core, fx, c(b"Alt Gain\0"), c(b"ALT\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Level\0"),
            c(b"LVL\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.75,
        );
    }
}

/// `fx_alt` on the master only: the keys of `a` and other names, MIX and default, so that the pages and the words of the DSP row differ from `a`, which takes a send cell.
pub fn fx_alt_master(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Alt Gain\0"), c(b"ALT\0"));
        build::fx_mix(i.core, fx, 32);
        let p = build::fx_add_page(i.core, fx, c(b"Alt Gain\0"), c(b"ALT\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Level\0"),
            c(b"LVL\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.75,
        );
    }
}

/// Four effects and four DSP rows, where the image has page rows for three (`image`: `PAGES`): the first three pages are written, the fourth effect finds no page row,
/// which `apply` refuses (`E_PAGE_FULL`).
pub fn four_effects(i: &mut Init) {
    effects(i, 4);
}

/// The same with three effects: all of them find a page row.
pub fn three_effects(i: &mut Init) {
    effects(i, 3);
}

/// A module with four DSP rows and `n` effects with a page each.
pub fn four_rows(init: fn(&mut Init)) -> Module {
    Module {
        dsp: Dsp {
            fxs: 4,
            salt: 1,
            ..Dsp::default()
        },
        ..module(3, keys_four, init, 1)
    }
}

pub fn effects(i: &mut Init, n: u32) {
    unsafe {
        for n in 0..n {
            let fx = build::add_fx(i.core, i.ctx(), n, c(b"Late Gain\0"), c(b"LAT\0"));
            let p = build::fx_add_page(i.core, fx, c(b"Late Gain\0"), c(b"LAT\0"));
            build::page_add_fx_param(
                i.core,
                p,
                c(b"Gain\0"),
                c(b"GAIN\0"),
                DK_PERCENT,
                0.0,
                1.27,
                0.5,
            );
        }
    }
}

pub fn keys_of(id: u32) -> KeysCopy {
    let mut k = KeysCopy::empty();
    k.add_key(SERVICE_EFFECT, KIND_EFFECT, id).unwrap();
    k
}
pub fn keys_a() -> KeysCopy {
    keys_of(ID_A)
}
pub fn keys_b() -> KeysCopy {
    keys_of(ID_B)
}
pub fn keys_four() -> KeysCopy {
    let mut k = keys_of(ID_L1);
    for i in 1..4 {
        k.add_key(SERVICE_EFFECT, KIND_EFFECT, ID_L1 + i).unwrap();
    }
    k
}
/// A keys table without the effect's row: `init` names an effect index the table does not have, which the commit refuses.
pub fn keys_none() -> KeysCopy {
    KeysCopy::empty()
}

pub fn module(sel: u32, keys: fn() -> KeysCopy, init: fn(&mut Init), salt: u32) -> Module {
    Module {
        sel,
        keys,
        groups: &[],
        init,
        dsp: Dsp {
            fxs: 1,
            salt,
            ..Dsp::default()
        },
    }
}

/// `n` effects that may run on the send bus and default to it, one page each.
pub fn send_effects_of(i: &mut Init, n: u32) {
    unsafe {
        for n in 0..n {
            let fx = build::add_fx(i.core, i.ctx(), n, c(b"Send Gain\0"), c(b"SND\0"));
            build::fx_routes(i.core, fx, ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND);
            let p = build::fx_add_page(i.core, fx, c(b"Send Gain\0"), c(b"SND\0"));
            build::page_add_fx_param(
                i.core,
                p,
                c(b"Gain\0"),
                c(b"GAIN\0"),
                DK_PERCENT,
                0.0,
                1.27,
                0.5,
            );
        }
    }
}

pub fn one_send_effect(i: &mut Init) {
    send_effects_of(i, 1);
}

pub fn two_send_effects(i: &mut Init) {
    send_effects_of(i, 2);
}
