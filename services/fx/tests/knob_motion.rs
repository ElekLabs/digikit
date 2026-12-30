//! The words the knobs give the DSP: a row's p0 to p7, control word and MIX in one transfer, and when the control word makes the DSP's smoother jump
//! (`services/fx/dks/dsp/fx-smooth.inc`).
mod fixture;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{FXW_P0, FX_ROW_WORDS, PH_IDLE, PH_SEND, WIN_FX};
use dkrt_abi::link::RUN_WORDS;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_sdk::declaration as layout;
use dkrt_test_support::contract::{locked, Fixture, Init, Lifecycle};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::DK_SVC_OWNER;
use fixture::probe::*;
use fixture::project::*;
use fixture::*;

/// The places of the control word and MIX in a transfer.
const CONTROL: usize = 8;
const MIX: usize = 9;

/// The transfers of the knob words of effect row 0 (the image's row 6) sent so far.
fn runs(l: &Lifecycle<'_, Provided<FxRecipe>>) -> Vec<Vec<u32>> {
    let link = l.core.link.borrow();
    let at = FX_ROW_WORDS * 6 + FXW_P0;
    (0..link.t.wire.len())
        .filter(|&i| {
            link.t.wire[i].win == WIN_FX
                && link.t.wire[i].dst == at
                && link.t.wire[i].bytes.len() > 4
        })
        .map(|i| link.t.transfer(i))
        .collect()
}

/// One pass of the UI loop, then the link sends what it holds.
fn settle(l: &Lifecycle<'_, Provided<FxRecipe>>) {
    pass(l);
    for _ in 0..200 {
        unsafe { l.core.link.borrow_mut().pump() };
    }
}

/// The live kit: kit `KIT_A` and `KIT_B` of the project.
const KIT_A: u32 = 0;
const KIT_B: u32 = 1;

/// Kit `kit` holds `gain` and `mix` for effect row 0.
fn kit_holds(l: &Lifecycle<'_, Provided<FxRecipe>>, kit: u32, gain: i32, mix: i32) {
    set_word(&l.core, kit, 0, 0, gain);
    set_word(&l.core, kit, 0, 7, mix);
}

fn live_kit(l: &Lifecycle<'_, Provided<FxRecipe>>, kit: u32) {
    unsafe { l.core.wr(KIT_CELL, word_at(kit, 0, 0) - 0x14) };
}

/// The float of the raw value `raw` of the GAIN knob (0 to 1.27).
fn gain(raw: i32) -> u32 {
    (1.27 * (raw as f32 / 32512.0)).to_bits()
}

/// An effect in row 0 with the kit `KIT_A` live and settled.
fn loaded(f: &'static Fixture) -> Run {
    let r = run(f);
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a), dkrt_sdk::OK);
    settle(&r.l);
    r
}

#[test]
fn a_load_sends_the_row_as_one_transfer_of_the_kits_values() {
    let _g = locked();
    let r = loaded(fixture_with_project());
    let l = &r.l;
    let sent = runs(l);
    let last = sent.last().expect("the row was sent");
    assert_eq!(last.len(), RUN_WORDS);
    // the arrival seeded the kit with the defaults: GAIN 0.5, MIX 127
    // bit for bit the declared float: the float of the raw value 0x3200 is one bit lower
    assert_eq!(last[0], 0.5f32.to_bits());
    assert_eq!(
        &last[1..CONTROL],
        &[0; 7],
        "the words without a knob keep the declared ones"
    );
    assert_eq!(last[MIX], 1.0f32.to_bits());
    assert_ne!(last[CONTROL] >> 8, 0, "the first transfer jumps");
}

#[test]
fn a_turn_keeps_the_control_word_and_a_new_kit_gives_a_new_one() {
    let _g = locked();
    let r = loaded(fixture_with_project());
    let l = &r.l;
    let first = runs(l).pop().unwrap();
    kit_holds(l, KIT_A, 0x1000, 0x7f00);
    settle(l);
    let turned = runs(l).pop().unwrap();
    assert_eq!((turned[0], turned[CONTROL]), (gain(0x1000), first[CONTROL]));
    // another kit with other values
    kit_holds(l, KIT_B, 0x2000, 0x4000);
    live_kit(l, KIT_B);
    settle(l);
    let new = runs(l).pop().unwrap();
    assert_eq!(new[0], gain(0x2000));
    assert_ne!(new[CONTROL], turned[CONTROL]);
    // another kit with the same values: the control word still goes
    kit_holds(l, KIT_A, 0x2000, 0x4000);
    live_kit(l, KIT_A);
    let n = runs(l).len();
    settle(l);
    assert_eq!(runs(l).len(), n + 1);
}

#[test]
fn a_kit_the_stock_loader_ran_on_jumps() {
    let _g = locked();
    let r = loaded(fixture_with_project());
    let l = &r.l;
    let before = runs(l).pop().unwrap();
    // what the hook of the stock loader leaves
    loader_ran_on(0);
    settle(l);
    assert_ne!(runs(l).pop().unwrap()[CONTROL], before[CONTROL]);
}

#[test]
fn a_new_kit_during_a_load_goes_when_the_rows_are_free() {
    let _g = locked();
    let r = loaded(fixture_with_project());
    let l = &r.l;
    let before = runs(l).pop().unwrap();
    let n = runs(l).len();
    l.core.dsp().phase = PH_SEND;
    kit_holds(l, KIT_B, 0x2000, 0x4000);
    live_kit(l, KIT_B);
    settle(l);
    kit_holds(l, KIT_B, 0x2100, 0x4000);
    settle(l);
    assert_eq!(runs(l).len(), n, "nothing while a load is going on");
    l.core.dsp().phase = PH_IDLE;
    settle(l);
    let sent = runs(l);
    assert_eq!(sent.len(), n + 1);
    assert_eq!(sent[n][0], gain(0x2100), "the newest value");
    assert_ne!(sent[n][CONTROL], before[CONTROL], "as a jump");
}

#[test]
fn a_knob_turned_while_the_jump_is_on_the_wire_follows_it() {
    let _g = locked();
    let r = loaded(fixture_with_project());
    let l = &r.l;
    kit_holds(l, KIT_B, 0x2000, 0x4000);
    live_kit(l, KIT_B);
    let n = runs(l).len();
    pass(l);
    while runs(l).len() == n {
        unsafe { l.core.link.borrow_mut().pump() }; // the jump goes on the wire
    }
    kit_holds(l, KIT_B, 0x2200, 0x4000);
    settle(l);
    let sent = runs(l);
    assert_eq!(sent.len(), n + 2);
    assert_eq!((sent[n][0], sent[n + 1][0]), (gain(0x2000), gain(0x2200)));
    assert_eq!(sent[n][CONTROL], sent[n + 1][CONTROL]);
}

/// The word of a knob that never changed stays the declared default; once changed, it is the float of the raw value, also back at the default's raw value.
#[test]
fn a_knob_keeps_its_declared_float_until_it_changes() {
    let _g = locked();
    let r = loaded(fixture_with_project());
    let l = &r.l;
    // MIX alone changes
    kit_holds(l, KIT_A, 0x3200, 0x4000);
    settle(l);
    assert_eq!(runs(l).pop().unwrap()[0], 0.5f32.to_bits());
    kit_holds(l, KIT_A, 0x1000, 0x4000);
    settle(l);
    kit_holds(l, KIT_A, 0x3200, 0x4000);
    settle(l);
    assert_eq!(runs(l).pop().unwrap()[0], gain(0x3200));
}

/// The module of `dyn_fx_gain` with its knob declared `DK_PARAM_STEPPED`.
fn stepped_gain(i: &mut Init) {
    let mut d = Entries::new();
    let fx = d.effect("Test Gain", "GAN");
    d.knob(fx, "Gain", "GAIN", DK_PERCENT, [0.0, 1.27, 0.5]);
    d.0.parameters.last_mut().unwrap().flags |= layout::PARAMETER_FLAG_STEPPED as u16;
    declares(i, &d);
}

#[test]
fn the_control_word_names_the_stepped_knobs() {
    let _g = locked();
    let mut f = fixture(DT2.id);
    f.image = kit_image;
    f.a = module(0, keys_a, stepped_gain, 1);
    let r = loaded(Box::leak(Box::new(f)));
    let l = &r.l;
    assert_eq!(runs(l).pop().unwrap()[CONTROL] & 0xff, 1);
}
