//! The interpreter of the generator language's bytecode. `no_std`, no allocation, no 128-bit integers, no unsafe.
//!
//! [`ScriptVm`] owns the loaded script and the memory of a run: `load` verifies the bytes, `run` makes the step mask of one pass. The
//! instruction set and the limits come from `packages/script-lang/decl`; `tests/script-vm.contract.test.json` holds what every build
//! of the interpreter must give.
#![no_std]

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

pub use error::Error;
pub use inputs::{Inputs, Mask};
pub use isa::{MASK_BYTES, MAX_BYTES, MAX_LIST, MAX_PARAMS};
pub use script_vm::ScriptVm;
