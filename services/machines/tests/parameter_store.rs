//! What the parameter store of the machines does of its own: a parameter is read and written only on a track that has its machine, and
//! before the project is made the answer is that there is none. The rules every store keeps are the shared
//! suite's (`contract.rs`).
mod fixture;
use dkrt_abi::declared::unit_kind;
use dkrt_abi::parameter::{ParameterPlace, ParameterRange, Track};
use dkrt_abi::profiles::DT2;
use dkrt_abi::provider::ParameterStore;
use dkrt_sdk::proto::E_SET_NO_PROJECT;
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
    l.core.track_types.borrow_mut().insert(2, 0);
    l.driver.with_instance(|machines| {
        for own in [0u16, 1] {
            let at = ParameterPlace {
                owner: 1,
                unit_kind: unit_kind::MACHINE as u8,
                unit: own,
                in_unit: 0,
                in_kind: own,
            };
            let row =
                |track| machines.row_code(&l.core, &at, track, &mut ParameterRange::default());
            assert!(row(None).is_ok(), "machine {own}");
            assert_eq!(row(Some(Track(u32::from(own)))), row(None), "machine {own}");
            for other in [1 - own, 2] {
                let got = row(Some(Track(u32::from(other))));
                assert_eq!(got, Err(E_NOT_FOUND), "machine {own} on track {other}");
            }
            // track 3 has no type, as every track before the project is made
            assert_eq!(row(Some(Track(3))), Err(E_SET_NO_PROJECT), "machine {own}");
        }
    });
}
