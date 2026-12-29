//! The example modules of fx: what each declares (its `init` puts the entries where the core gives them from), their keys and the `Module` that the suite and the own tests load.
use dkrt_abi::keys::KeysCopy;
use dkrt_sdk::records::{KIND_EFFECT, SERVICE_EFFECT};
use dkrt_svc_fx::declared::{ROUTE_MASTER, ROUTE_SEND};
use dkrt_test_support::contract::{Dsp, Init, Module};

#[path = "../declared/mod.rs"]
mod declared;
pub use declared::Module as Entries;

/// The entries of the module that loads.
pub fn declares(i: &mut Init, entries: &Entries) {
    let owner = i.rec as u8 + 1;
    i.core
        .declared
        .borrow_mut()
        .insert(owner, entries.0.clone());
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

/// A module of one effect with one knob: the routes (`None`: none declared), the MIX default and the knob's default.
fn one_effect(
    i: &mut Init,
    (name, short): (&str, &str),
    routes: Option<(u32, u32)>,
    mix: Option<u32>,
    (knob, knob_short, def): (&str, &str, f32),
) {
    let mut d = Entries::new();
    let fx = d.effect(name, short);
    if let Some((allowed, def)) = routes {
        d.routes(fx, allowed, def);
    }
    if let Some(mix) = mix {
        d.mix(fx, mix);
    }
    d.knob(fx, knob, knob_short, DK_PERCENT, [0.0, 1.27, def]);
    declares(i, &d);
}

const SEND: Option<(u32, u32)> = Some((ROUTE_MASTER | ROUTE_SEND, ROUTE_SEND));

/// `tests/fixtures/modules/dyn-fx-gain`: the effect `gain` (index 0) and the GAIN knob, default 0.5; the effect runs on the master.
pub fn dyn_fx_gain(i: &mut Init) {
    one_effect(i, ("Test Gain", "GAN"), None, None, ("Gain", "GAIN", 0.5));
}

/// `tests/fixtures/modules/dyn-fx-gain-b`: the same effect with MIX 64 and the default 0.25.
pub fn dyn_fx_gain_b(i: &mut Init) {
    one_effect(
        i,
        ("Test Gain B", "GNB"),
        None,
        Some(64),
        ("Gain", "GAIN", 0.25),
    );
}

/// `dyn_fx_gain` that may also run on the send bus and defaults to it: its load takes a DSP row, its knob rows and a send cell, which are the pools of the service.
pub fn dyn_fx_gain_send(i: &mut Init) {
    one_effect(i, ("Test Gain", "GAN"), SEND, None, ("Gain", "GAIN", 0.5));
}

/// `dyn_fx_gain_b` with the send route as well.
pub fn dyn_fx_gain_b_send(i: &mut Init) {
    one_effect(
        i,
        ("Test Gain B", "GNB"),
        SEND,
        Some(64),
        ("Gain", "GAIN", 0.25),
    );
}

/// The effect of `a` for another module key set: the key of `a`, other names, MIX, default and routes (master and send, default send), so the send cells and the
/// page of the effect hold other words.
pub fn fx_alt(i: &mut Init) {
    one_effect(
        i,
        ("Alt Gain", "ALT"),
        SEND,
        Some(32),
        ("Level", "LVL", 0.75),
    );
}

/// `fx_alt` on the master only: the keys of `a` and other names, MIX and default, so that the pages and the words of the DSP row differ from `a`, which takes a send cell.
pub fn fx_alt_master(i: &mut Init) {
    one_effect(
        i,
        ("Alt Gain", "ALT"),
        None,
        Some(32),
        ("Level", "LVL", 0.75),
    );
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
pub fn four_rows(keys: fn() -> KeysCopy, init: fn(&mut Init)) -> Module {
    Module {
        dsp: Dsp {
            fxs: 4,
            salt: 1,
            ..Dsp::default()
        },
        ..module(3, keys, init, 1)
    }
}

/// `n` effects with a knob each, on the routes given.
fn many(i: &mut Init, n: u32, (name, short): (&str, &str), routes: Option<(u32, u32)>) {
    let mut d = Entries::new();
    for _ in 0..n {
        let fx = d.effect(name, short);
        if let Some((allowed, def)) = routes {
            d.routes(fx, allowed, def);
        }
        d.knob(fx, "Gain", "GAIN", DK_PERCENT, [0.0, 1.27, 0.5]);
    }
    declares(i, &d);
}

pub fn effects(i: &mut Init, n: u32) {
    many(i, n, ("Late Gain", "LAT"), None);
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
/// `n` keys from `ID_L1`: a module's keys table has a row for each effect it declares.
fn keys_from_late(n: u32) -> KeysCopy {
    let mut k = keys_of(ID_L1);
    for i in 1..n {
        k.add_key(SERVICE_EFFECT, KIND_EFFECT, ID_L1 + i).unwrap();
    }
    k
}
pub fn keys_two() -> KeysCopy {
    keys_from_late(2)
}
pub fn keys_three() -> KeysCopy {
    keys_from_late(3)
}
pub fn keys_four() -> KeysCopy {
    keys_from_late(4)
}
/// A keys table without the effect's row: the module declares more effects than its keys list, which the commit refuses.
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

/// `n` effects that may run on the send bus and default to it.
pub fn send_effects_of(i: &mut Init, n: u32) {
    many(i, n, ("Send Gain", "SND"), SEND);
}

pub fn one_send_effect(i: &mut Init) {
    send_effects_of(i, 1);
}

pub fn two_send_effects(i: &mut Init) {
    send_effects_of(i, 2);
}
