//! The glyph table of the effect pages: a knob's glyph enters it with the effect and leaves with it.
mod fixture;
use dkrt_abi::profiles::ALL;
use dkrt_test_support::contract::{locked, Init, Lifecycle};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::*;

/// The parameter code that has a glyph of the effect pages' table, among the codes of the first page words (the test finds it by asking each).
fn glyph_code() -> Option<(u32, u32)> {
    (0..0x400).find_map(|code| dkrt_svc_fx::knobs::glyph_entry(code).map(|e| (code, e.glyph)))
}

/// `dyn_fx_gain` whose GAIN knob has a glyph.
fn glyph_fx(i: &mut Init) {
    unsafe {
        let fx = build::add_fx(i.core, i.ctx(), 0, c(b"Test Gain\0"), c(b"GAN\0"));
        let p = build::fx_add_page(i.core, fx, c(b"Test Gain\0"), c(b"GAN\0"));
        let k = build::page_add_fx_param(
            i.core,
            p,
            c(b"Gain\0"),
            c(b"GAIN\0"),
            DK_PERCENT,
            0.0,
            1.27,
            0.5,
        );
        build::param_glyph(i.core, k, 0x7000);
    }
}

/// An effect enters the glyphs of its knobs in the table of the effect pages when it loads and takes every code of its page back when it unloads (which is what unloading the fx service
/// does to each of its effects), so no entry points into the image of an effect that left.
#[test]
fn an_effect_unload_takes_its_glyphs_out_of_the_table() {
    let _g = locked();
    let f = fixture(
        ALL.iter()
            .find(|p| p.dyn_types > 0)
            .expect("a device with a DSP")
            .id,
    );
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    assert_eq!(glyph_code(), None, "no glyph before the effect loads");
    let glyphed = module(0, keys_a, glyph_fx, 1);
    assert_eq!(l.load(0, &glyphed), dkrt_sdk::OK);
    let (_, glyph) = glyph_code().expect("the knob has its glyph");
    assert_eq!(glyph, 0x7000);
    l.unload(0);
    assert_eq!(glyph_code(), None, "the unload cleared the knob's code");
}
