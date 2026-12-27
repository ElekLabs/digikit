//! What the parameter store of the machines does of its own: a parameter is read and written only on a track that has its machine. The rules every store keeps are the shared
//! suite's (`contract.rs`).
mod fixture;
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::Track;
use dkrt_abi::profiles::DT2;
use dkrt_abi::provider::ParameterStore;
use dkrt_sdk::{E_NOT_FOUND, OK};
use dkrt_svc_machines::published::types_of;
use dkrt_test_support::contract::{locked, Init, Lifecycle};
use dkrt_test_support::Provided;
#[allow(unused_imports)]
pub use fixture::file::*;
use fixture::*;

fn two_machines(i: &mut Init) {
    let mut d = Entries::new();
    for (name, knob) in [("One", "Drive"), ("Two", "Tone")] {
        let m = d.machine(name, name);
        d.knob(m, knob, knob, 0);
    }
    declares(i, &d);
}

fn keys_two() -> dkrt_abi::keys::KeysCopy {
    let mut keys = keys_of(&[DYN_TYPE_FIRST, DYN_TYPE_FIRST + 5]);
    (keys.machine_rows, keys.page_rows) = (2, 2);
    keys
}

#[test]
fn a_parameter_is_there_only_on_the_track_of_its_machine() {
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    let mut module = module(0, keys_two, two_machines, 1);
    module.dsp.voices = 2;
    assert_eq!(l.load(0, &module), OK);
    let mut types = [0u8; 8];
    assert_eq!(types_of(&l.core, &reg().types, 1, &mut types), 2);
    l.core.track_types.borrow_mut().insert(0, types[0].into());
    l.core.track_types.borrow_mut().insert(1, types[1].into());
    l.driver.with_instance(|machines| {
        for (name, own) in [("Drive", 0), ("Tone", 1)] {
            let id = TargetId::new(dkheader::name_hash("fake"), dkheader::name_hash(name));
            let row = machines.find(&l.core, id).expect("declared");
            assert!(
                machines.row_code(&l.core, row, Track(own)).is_ok(),
                "{name}"
            );
            for other in [1 - own, 2] {
                assert_eq!(
                    machines.row_code(&l.core, row, Track(other)),
                    Err(E_NOT_FOUND),
                    "{name} on track {other}"
                );
            }
        }
    });
}
