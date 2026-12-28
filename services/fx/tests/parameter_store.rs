//! What the parameter store of the effects does of its own: which row is which declared parameter. The rules every store keeps are the shared suite's (`contract.rs`).
mod fixture;
use dkrt_abi::declared::unit_kind;
use dkrt_abi::parameter::{ParameterPlace, ParameterRange};
use dkrt_abi::profiles::DT2;
use dkrt_abi::provider::ParameterStore;
use dkrt_sdk::{E_NOT_FOUND, OK};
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

/// Each effect's knobs are at their own rows, and the MIX knob, which no module declares, is no parameter.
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
    let found = l.driver.with_instance(|fx| {
        [(0, 0), (1, 0), (1, 1)].map(|(unit, in_unit)| {
            let at = ParameterPlace {
                owner: 1,
                unit_kind: unit_kind::EFFECT as u8,
                unit,
                in_unit,
                in_kind: 0,
            };
            fx.row_code(&l.core, &at, None, &mut ParameterRange::default())
                .map(|code| code.0)
        })
    });
    // the test image starts the knob rows at code 40; eight words to an effect row
    assert_eq!(found, [Ok(40), Ok(48), Ok(49)]);
    // past the knobs of an effect there is only MIX, which no module declares
    let mix = l.driver.with_instance(|fx| {
        let at = ParameterPlace {
            owner: 1,
            unit_kind: unit_kind::EFFECT as u8,
            unit: 0,
            in_unit: 7,
            in_kind: 0,
        };
        fx.row_code(&l.core, &at, None, &mut ParameterRange::default())
    });
    assert_eq!(mix, Err(E_NOT_FOUND));
}
