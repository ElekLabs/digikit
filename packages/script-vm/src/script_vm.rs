//! The loaded script and the interpreter that runs it.

use crate::error::Error;
use crate::inputs::{Inputs, Mask};
use crate::interpreter::Interpreter;
use crate::isa::{BUDGET, MAX_BYTES};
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

    /// Verifies `bytes` and loads them. A refused file keeps the old script.
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let layout = Program::parse(bytes)?.layout();
        // an unfinished run belongs to the old script
        self.interpreter.stop();
        // `parse` refuses a longer file
        let room = self.bytes.get_mut(..bytes.len()).ok_or(Error::BadFile)?;
        room.copy_from_slice(bytes);
        self.len = bytes.len();
        self.layout = layout;
        Ok(())
    }

    /// Makes the step mask of one pass. The result depends only on the script and the inputs.
    /// A failed or repeated run changes nothing.
    pub fn run(&mut self, inputs: &Inputs) -> Result<Mask, Error> {
        self.start(inputs)?;
        loop {
            if let Some(mask) = self.step(BUDGET)? {
                return Ok(mask);
            }
        }
    }

    /// Starts a run for `step`. An unfinished run is dropped.
    pub fn start(&mut self, inputs: &Inputs) -> Result<(), Error> {
        if self.len == 0 {
            return Err(Error::Empty);
        }
        let program = Program::verified(&self.bytes, self.layout);
        self.interpreter.start(&program, inputs)
    }

    /// Runs `units` budget units (loop turns, calls and `highest` items).
    /// `Some`: the run ended with this result. `None`: call again. An error ends the run.
    /// `Empty`: no run is started.
    pub fn step(&mut self, units: usize) -> Result<Option<Mask>, Error> {
        let program = Program::verified(&self.bytes, self.layout);
        self.interpreter.step(&program, units)
    }
}

impl Default for ScriptVm {
    fn default() -> ScriptVm {
        ScriptVm::new()
    }
}
