//! What the parameter store of the effects does of its own: which row is which declared parameter. The rules every store keeps are the shared suite's (`contract.rs`).
mod fixture;
use dkrt_abi::binding::TargetId;
use dkrt_abi::profiles::DT2;
use dkrt_abi::provider::ParameterStore;
use dkrt_sdk::OK;
use dkrt_test_support::contract::{locked, Dsp, Init, Lifecycle, Module};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::*;
use fixture::*;

fn two_effects(i: &mut Init) {
    let mut d = Entries::new();
    let one = d.effect("One", "ONE");
    d.knob(one, "Drive", "DRV", DK_PERCENT, [0.0, 1.0, 0.0]);
    let two = d.effect("Two", "TWO");
    d.knob(two, "Tone", "TONE", DK_PERCENT, [0.0, 1.0, 0.0]);
    d.knob(two, "Size", "SIZE", DK_PERCENT, [0.0, 1.0, 0.0]);
    declares(i, &d);
}

/// Each effect's knobs are found at their own rows, and the MIX knob, which no module declares, is no parameter.
#[test]
fn each_effect_of_a_module_has_its_own_parameters() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<FxRecipe>>::new(&f);
    let module = Module {
        dsp: Dsp {
            fxs: 2,
            salt: 1,
            ..Dsp::default()
        },
        ..module(0, keys_two, two_effects, 1)
    };
    assert_eq!(l.load(0, &module), OK);
    let id = |name| TargetId::new(dkheader::name_hash("fake"), dkheader::name_hash(name));
    let found = l.driver.with_instance(|fx| {
        let listed: Vec<_> = (0..)
            .map_while(|n| fx.id_at(&l.core, n))
            .collect::<Vec<_>>();
        assert_eq!(listed, [id("Drive"), id("Tone"), id("Size")]);
        listed
            .iter()
            .map(|&p| {
                let row = fx.find(&l.core, p).expect("listed");
                let info = fx.info(&l.core, row);
                (row.0 % 8, info.short_label[0])
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(found, vec![(0, b'D'), (0, b'T'), (1, b'S')]);
}
