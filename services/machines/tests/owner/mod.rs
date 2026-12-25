//! An owner of a test's own: its type numbers are kept in a table made for it, so that no test sees the numbers of another.
#![allow(dead_code)]
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::type_numbers::{State, TypeNumbers};
use dkrt_svc_machines::voices::voice_rows::{RowsImage, VoiceRows};

pub fn numbers() -> TypeNumbers {
    TypeNumbers::new(Box::leak(Box::new(State::new())))
}

pub fn owner() -> Machines {
    Machines::new(numbers())
}

/// Put rows into `rows` that no run of the service gives on demand: `write` changes a copy of them.
pub fn seed(rows: &mut VoiceRows, write: impl FnOnce(&mut RowsImage)) {
    let mut image = rows.image();
    write(&mut image);
    rows.load(image);
}
