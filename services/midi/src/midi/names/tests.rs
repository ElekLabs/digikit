use super::*;
use crate::fake::FakeFirmware;
use dkrt_abi::binding::TargetId;
use dkrt_test_support::FakeCore;
use std::vec::Vec;

fn text_of(field: &[u8]) -> &[u8] {
    &field[..field.iter().position(|&b| b == 0).unwrap_or(field.len())]
}

#[test]
fn a_module_knob_has_the_title_of_its_module_and_its_label() {
    let core = FakeCore::new();
    core.loaded
        .borrow_mut()
        .push((b"author/name\0".to_vec(), Vec::new()));
    core.titles.borrow_mut().push((1, b"Shot".to_vec()));
    let midi = Midi::new(FakeFirmware::default());
    let param = TargetId::new(dkheader::name_hash_bytes(b"author/name"), 5);
    midi.host.parameters.borrow_mut().push((param, "Tune"));
    let m = Mapping {
        target: MODULE << 5,
        param,
        ..Mapping::NONE
    };
    let mut out = Names::EMPTY;
    midi.names(&core, &m, &mut out).expect("names");
    assert_eq!(text_of(&out.owner), b"Shot");
    assert_eq!(text_of(&out.name), b"Tune");
    core.titles.borrow_mut().clear();
    midi.names(&core, &m, &mut out).expect("names");
    assert_eq!(text_of(&out.owner), b"author/name", "no title: the id");
    // a module that is not loaded has no name
    midi.host.parameters.borrow_mut().clear();
    assert_eq!(midi.names(&core, &m, &mut out), Err(E_NOT_FOUND));
    assert_eq!(out, Names::EMPTY);
}
