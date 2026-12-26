//! What the loaded modules declare with tables (docs/design/parameter-table.md).
use dkrt_abi::declared::{
    DeclaredCounts, DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter,
};
use dkrt_sdk::E_NOT_FOUND;

pub(crate) fn counts(_rec: usize) -> DeclaredCounts {
    DeclaredCounts::default()
}

pub(crate) fn machine(_owner: u8, _index: u32, _out: &mut DeclaredMachine) -> i32 {
    E_NOT_FOUND
}

pub(crate) fn effect(_owner: u8, _index: u32, _out: &mut DeclaredEffect) -> i32 {
    E_NOT_FOUND
}

pub(crate) fn parameter(_owner: u8, _index: u32, _out: &mut DeclaredParameter) -> i32 {
    E_NOT_FOUND
}

pub(crate) fn page(_owner: u8, _index: u32, _out: &mut DeclaredPage) -> i32 {
    E_NOT_FOUND
}
