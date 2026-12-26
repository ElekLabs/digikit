//! What the commit refuses of a module's effect tables, and that a refused load leaves nothing behind.
mod declared_effect;
mod fixture;
use declared_effect::*;
use dkrt_sdk::*;
use dkrt_test_support::contract::{locked, Init, Lifecycle};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
use fixture::probe::*;
use fixture::*;

/// `init` loaded as `module`: the status, with nothing left behind by a refusal.
fn refused(module: dkrt_test_support::contract::Module) -> i32 {
    let _g = locked();
    let f = Box::leak(Box::new(fixture(dkrt_abi::profiles::DT2.id)));
    let l = Lifecycle::<Provided<FxRecipe>>::new(f);
    pass(&l);
    let before = l.snapshot();
    let status = l.load(0, &module);
    pass(&l);
    // a row a load took and gave back holds the service's free values, which the fixture names
    let after = l.snapshot().without_kept(
        &before,
        &|at, value| (f.kept)(&l.core, at, value),
        &|at, byte| (f.rows.kept)(&l.core, at, byte),
    );
    assert_eq!(after.diff(&before), "", "a refused load leaves nothing");
    status
}

fn a_table_and_a_call(i: &mut Init) {
    ascend_table(i);
    ascend_calls(i);
}

#[test]
fn a_table_and_builder_calls_for_effects_together_are_refused() {
    assert_eq!(refused(effect_module(a_table_and_a_call)), E_DECL_TWICE);
}

#[test]
fn a_table_of_another_number_of_effects_than_the_keys_table_is_refused() {
    let module = module(0, keys_four, ascend_table, 1);
    assert_eq!(refused(module), E_DECL_ID);
}

#[test]
fn a_declaration_the_check_does_not_accept_is_refused() {
    fn empty_range(i: &mut Init) {
        let (mut image, exports) = tables(&ASCEND);
        // the first knob's `dsp_max` becomes its `dsp_min`
        let knob = u32::from_be_bytes(exports[20..24].try_into().unwrap()) as usize;
        let min = knob + dkrt_sdk::declaration::PARAMETER_DEF_DSP_MIN as usize;
        let max = knob + dkrt_sdk::declaration::PARAMETER_DEF_DSP_MAX as usize;
        image.copy_within(min..min + 4, max);
        i.declare(image, exports);
    }
    assert_eq!(refused(effect_module(empty_range)), E_FORMAT);
}
