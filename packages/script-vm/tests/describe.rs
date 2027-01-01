//! `describe` over the bytes the compiler wrote (`script-vm.bytecode.json`).

use script_vm::{Error, describe};
use serde_json::Value;

fn bytecode(script: &str) -> Vec<u8> {
    let all: Value = serde_json::from_str(include_str!("script-vm.bytecode.json")).unwrap();
    let hex = all[script].as_str().unwrap();
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn a_file_gives_its_params_and_what_it_reads() {
    let bytes = bytecode("wander");
    let found = describe(&bytes).unwrap();
    let params: Vec<_> = found
        .params()
        .map(|p| (p.name, p.min, p.max, p.default))
        .collect();
    assert_eq!(
        params,
        [
            (&b"density"[..], 1, 16, 6),
            (b"drift", 0, 4, 1),
            (b"accent", 0, 100, 60),
            (b"loop", 0, 16, 4),
        ]
    );
    assert!(found.reads_previous);
    assert!(!found.reads_trigs);
}

#[test]
fn a_file_gives_its_description_and_the_names_of_its_choices() {
    let bytes = bytecode("choice");
    let found = describe(&bytes).unwrap();
    assert_eq!(found.description, b"A step by name.");
    let choices: Vec<_> = found
        .params()
        .map(|p| (p.name, p.max, p.default, p.choice_count, p.choices))
        .collect();
    assert_eq!(choices, [(&b"step"[..], 1, 1, 2, &b"First\0Second\0"[..])]);
}

#[test]
fn a_damaged_file_has_no_description() {
    let bytes = bytecode("wander");
    assert_eq!(describe(&bytes[..bytes.len() - 1]).err(), Some(Error::BadFile));
}
