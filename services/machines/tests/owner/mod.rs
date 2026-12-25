//! An owner of a test's own: its type numbers are kept in a table made for it, so that no test sees the numbers of another.
#![allow(dead_code)]
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::type_numbers::{State, TypeNumbers};

pub fn numbers() -> TypeNumbers {
    TypeNumbers::new(Box::leak(Box::new(State::new())))
}

pub fn owner() -> Machines {
    Machines::new(numbers())
}
