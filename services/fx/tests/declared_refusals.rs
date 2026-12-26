//! What `Build::declare` refuses, and that it then leaves the collection as it was.
use dkrt_sdk::*;
use dkrt_svc_fx::declared::{Builder, CollectionSize, EffectEntry, KnobEntry};
use dkrt_test_support::load_scratch;

const KNOB: KnobEntry = KnobEntry {
    label: b"Gain",
    short_label: b"GAIN",
    display: 1,
    dsp: [0, 0x3f80_0000, 0],
    glyph: 0,
};

fn effect<'a>(knobs: &'a [KnobEntry<'a>]) -> EffectEntry<'a> {
    EffectEntry {
        label: b"Gain",
        short_label: b"GAN",
        routes: 0,
        route_def: 0,
        mix_def: None,
        knobs,
    }
}

/// A collection with room for one effect.
fn one_effect() -> Box<Builder> {
    let size = CollectionSize {
        fxs: 1,
        pages: 1,
        params: 7,
    };
    let mut b = Box::new(Builder::new());
    // SAFETY: the block is leaked, `size.bytes()` long
    unsafe { b.begin(0, &size, load_scratch(size.bytes())) };
    b
}

#[test]
fn another_number_of_effects_than_the_keys_table_has_is_refused() {
    let mut b = one_effect();
    let two = [effect(&[KNOB]), effect(&[KNOB])];
    assert_eq!(b.build_mut().declare(&two), Err(E_DECL_ID));
    assert!(b.build().is_empty());
}

#[test]
fn more_knobs_than_a_page_holds_are_refused() {
    let mut b = one_effect();
    let knobs = [KNOB; 8];
    assert_eq!(b.build_mut().declare(&[effect(&knobs)]), Err(E_DECL_FULL));
    assert!(b.build().is_empty());
}

#[test]
fn a_collection_that_already_holds_an_effect_is_not_declared_over() {
    let mut b = one_effect();
    assert_eq!(b.build_mut().declare(&[effect(&[KNOB])]), Ok(()));
    assert_eq!(b.build_mut().declare(&[effect(&[KNOB])]), Err(E_DECL_TWICE));
    assert_eq!(b.build().nf, 1);
}
