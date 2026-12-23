//! The page row of a loaded effect and its parameter records: the codes, the strings after an unload, and the range of a signed knob.
mod fixture;
use core::ptr::addr_of;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::{ALL, DT2};
use dkrt_svc_fx::image::{self};
use dkrt_test_support::contract::{locked, Init, Lifecycle};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::probe::*;
use fixture::*;

/// After an unload the name and title words of the effect's page row point to the service's empty string, not to the strings of the effect that left.
#[test]
fn an_unloaded_effect_page_row_points_to_the_empty_string() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let rows = DevAddr::of_static(addr_of!(image::DKRT_FXP_ROWS)).get();
    let words = || unsafe { (FwMem::rd(&l.core, rows), FwMem::rd(&l.core, rows + 4)) };
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let (tab, title) = words();
    let empty = DevAddr::of_static(addr_of!(image::DKRT_FXP_EMPTY)).get() + 12;
    assert!(
        tab != empty && title != empty,
        "a loaded page has its strings"
    );
    l.unload(0);
    assert_eq!(words(), (empty, empty));
    // the string is what `make_rep` writes for "": length 0, capacity 0, refcount 0xffffffff (all big-endian words), then the NUL
    // `make_rep` writes the buffer in the host's memory (the static itself), not through the core
    let at = addr_of!(image::DKRT_FXP_EMPTY) as *const u8;
    assert_eq!(
        at as usize % 4,
        0,
        "make_rep writes words: the buffer is aligned"
    );
    assert_eq!(empty, DevAddr::of_static(at).get() + 12);
    let word = |off: usize| unsafe { dkrt_abi::mem::rd32(at.add(off)) };
    assert_eq!((word(0), word(4), word(8)), (0, 0, 0xffff_ffff));
    assert_eq!(unsafe { *at.add(12) }, 0);
}

/// The page row of a loaded effect holds the nine parameter codes (the knob at position 0, MIX on the level slot, nothing between) and the parameter records of its two
/// knobs hold the value index, the raw range and the default (host successor of the code and record checks of the `fx-pages` device test).
#[test]
fn a_loaded_effect_page_row_holds_its_codes_and_the_parameter_records_of_its_knobs() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    let rows = DevAddr::of_static(addr_of!(image::DKRT_FXP_ROWS)).get();
    let codes: Vec<u32> = (0..9)
        .map(|i| unsafe { FwMem::rd(&l.core, rows + 8 + 4 * i) })
        .collect();
    let first = 40; // the effect knob block of `image`
    assert_eq!(
        codes,
        [first, 0, 0, 0, 0, 0, 0, 0, first + 7],
        "GAIN at knob A, empty B to H, MIX at LEVEL"
    );
    // the knob of a code: the mirror word of its parameter record (the value index of the knob) and the minimum, maximum and default of its registry row
    let record = |code: u32| -> Vec<u32> {
        let mirror = unsafe { FwMem::rd(&l.core, 0x10000 + 0x40 * code + 4) };
        let reg = 0x20000 + 0x20 * code + 8;
        let mut v = vec![mirror];
        v.extend((1..4).map(|i| unsafe { FwMem::rd(&l.core, reg + 4 * i + 4) }));
        v
    };
    assert_eq!(
        record(first),
        [0, 0, 0x7f00, 0x3200],
        "GAIN mirror, range, default"
    );
    assert_eq!(
        record(first + 7),
        [7, 0, 0x7f00, 0x7f00],
        "MIX mirror, range, default"
    );
}

/// `tests/fixtures/modules/dyn-fx-gain-bipolar/src/module.c`: one signed knob, BIAS from -64 to +63, with the default `def`.
fn signed_knob(i: &mut Init, def: f32) {
    const DK_BIPOLAR: u32 = 2;
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain Bipolar\0"), c(b"GBP\0"));
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain Bipolar\0"), c(b"GBP\0"));
        build::page_add_fx_param(
            i.core,
            p,
            c(b"Bias\0"),
            c(b"BIAS\0"),
            DK_BIPOLAR,
            -64.0,
            63.0,
            def,
        );
    }
}
fn dyn_fx_gain_bipolar(i: &mut Init) {
    signed_knob(i, 0.0);
}
fn signed_knob_at_the_bottom(i: &mut Init) {
    signed_knob(i, -64.0);
}
fn signed_knob_at_the_top(i: &mut Init) {
    signed_knob(i, 63.0);
}

/// A signed knob (display kind bipolar, -64 .. +63) lowers to the raw range 0 .. 0x7f00 of the kit's array with its default in the middle: the declared default 0 is raw
/// 0x4000, the ends -64 and +63 are 0 and 0x7f00. The float range of the knob (minimum and span) is what the page hands the DSP as the float word. MIX starts at the
/// declared wet default (127 * 256 = 0x7f00). Host successor of the raw `0x4000` default read by the `fx-bipolar` device test.
#[test]
fn a_signed_knob_lowers_to_the_range_0_to_7f00_with_its_default_in_the_middle() {
    let _g = locked();
    let f = fixture(any_dsp_device());
    for (init, def_raw) in [
        (dyn_fx_gain_bipolar as fn(&mut Init), 0x4000),
        (signed_knob_at_the_bottom, 0),
        (signed_knob_at_the_top, 0x7f00),
    ] {
        let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
        let m = module(0, keys_a, init, 1);
        assert_eq!(l.load(0, &m), dkrt_sdk::OK);
        let rows = DevAddr::of_static(addr_of!(image::DKRT_FXP_ROWS)).get();
        let first = 40; // the effect knob block of `image`
        let code = |at: u32| unsafe { FwMem::rd(&l.core, rows + 8 + 4 * at) };
        assert_eq!(
            [code(0), code(8)],
            [first, first + 7],
            "BIAS at knob A, MIX at LEVEL"
        );
        let record = |code: u32| -> Vec<u32> {
            let mirror = unsafe { FwMem::rd(&l.core, 0x10000 + 0x40 * code + 4) };
            let reg = 0x20000 + 0x20 * code + 8;
            let mut v = vec![mirror];
            v.extend((1..4).map(|i| unsafe { FwMem::rd(&l.core, reg + 4 * i + 4) }));
            v
        };
        assert_eq!(
            record(first),
            [0, 0, 0x7f00, def_raw],
            "BIAS mirror, raw range, default"
        );
        assert_eq!(record(first + 7), [7, 0, 0x7f00, 0x7f00], "MIX starts wet");
        let (range, def) = l
            .driver
            .with_instance(|fx| (fx.knobs().range(0, 0), fx.knobs().default_raw(0, 0)));
        assert_eq!(range.0, (-64.0f32).to_bits(), "float minimum of BIAS");
        assert_eq!(range.1, 127.0f32.to_bits(), "float span of BIAS");
        assert_eq!(def, def_raw as i32);
        l.unload(0);
    }
}
