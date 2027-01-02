//! The interpreter of the generator language's bytecode. `no_std`, no allocation, no 128-bit
//! integers,
//! no unsafe.
//!
//! [`ScriptVm`] holds one loaded script and the memory of a run. `load` verifies the bytes.
//! `run` makes the step mask of one pass. `describe` gives the params of a file. packages/script-lang/decl gives the instructions and
//! limits.
//! `tests/script-vm.contract.test.json` has the results that every build must give.
#![no_std]

mod description;
mod error;
mod inputs;
mod instruction;
mod interpreter;
#[rustfmt::skip]
mod isa;
mod memory;
mod program;
mod script_vm;
#[cfg(test)]
mod test_file;

pub use description::{Description, Param, describe};
pub use error::Error;
pub use inputs::{Inputs, Mask};
pub use isa::{MASK_BYTES, MAX_BYTES, MAX_LIST, MAX_PARAMS};
pub use script_vm::ScriptVm;
