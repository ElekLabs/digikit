//! What `Build::declare` refuses.
use dkrt_abi::declared::{unit_kind, DeclaredEffect, DeclaredParameter};
use dkrt_sdk::*;
use dkrt_svc_fx::declared::{Builder, CollectionSize};
use dkrt_test_support::{load_scratch, DeclaredFake, FakeCore};

fn module(effects: usize, knobs: usize) -> DeclaredFake {
    // one letter for every name: an entry has none empty
    let mut effect = DeclaredEffect::EMPTY;
    (effect.label[0], effect.short_label[0]) = (b'a', b'a');
    let mut knob = DeclaredParameter {
        unit_kind: unit_kind::EFFECT,
        unit: 0,
        ..DeclaredParameter::EMPTY
    };
    (knob.label[0], knob.short_label[0]) = (b'a', b'a');
    DeclaredFake {
        effects: vec![effect; effects],
        parameters: vec![knob; knobs],
        ..DeclaredFake::default()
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

fn declare(b: &mut Builder, module: DeclaredFake) -> Result<(), i32> {
    let core = FakeCore::new();
    let counts = module.counts();
    core.declared.borrow_mut().insert(1, module);
    b.build_mut().declare(&core, 1, counts)
}

#[test]
fn another_number_of_effects_than_the_keys_table_has_is_refused() {
    let mut b = one_effect();
    assert_eq!(declare(&mut b, module(2, 1)), Err(E_DECL_ID));
    assert!(b.build().is_empty());
}

#[test]
fn more_knobs_than_a_page_holds_are_refused() {
    let mut b = one_effect();
    assert_eq!(declare(&mut b, module(1, 8)), Err(E_DECL_FULL));
}

#[test]
fn a_collection_that_already_holds_an_effect_is_not_declared_over() {
    let mut b = one_effect();
    assert_eq!(declare(&mut b, module(1, 1)), Ok(()));
    // the later passes of a commit
    assert_eq!(declare(&mut b, module(1, 1)), Ok(()));
    b.build_mut().declared = false;
    assert_eq!(declare(&mut b, module(1, 1)), Err(E_DECL_TWICE));
    assert_eq!(b.build().nf, 1);
}
