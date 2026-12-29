//! The loaded script and the one interpreter that runs it.

use crate::error::Error;
use crate::inputs::{Inputs, Mask};
use crate::interpreter::Interpreter;
use crate::isa::MAX_BYTES;
use crate::program::{Layout, Program};

pub struct ScriptVm {
    bytes: [u8; MAX_BYTES],
    len: usize,
    layout: Layout,
    interpreter: Interpreter,
}

impl ScriptVm {
    pub const fn new() -> ScriptVm {
        ScriptVm {
            bytes: [0; MAX_BYTES],
            len: 0,
            layout: Layout::EMPTY,
            interpreter: Interpreter::new(),
        }
    }

    /// Verifies `bytes` and makes them the loaded script. A refused file leaves the loaded one as it was.
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let layout = Program::parse(bytes)?.layout();
        self.bytes[..bytes.len()].copy_from_slice(bytes);
        self.len = bytes.len();
        self.layout = layout;
        Ok(())
    }

    /// The step mask of one pass of the loaded script. It depends on the script and the inputs alone: the memory of a run is scratch,
    /// so a failed or repeated run changes nothing.
    pub fn run(&mut self, inputs: &Inputs) -> Result<Mask, Error> {
        if self.len == 0 {
            return Err(Error::Empty);
        }
        let program = Program::verified(&self.bytes[..self.len], self.layout);
        self.interpreter.run(&program, inputs)
    }
}

impl Default for ScriptVm {
    fn default() -> ScriptVm {
        ScriptVm::new()
    }
}
