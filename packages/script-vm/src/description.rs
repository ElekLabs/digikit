//! What a bytecode file declares, for a host that shows its params before a run.

use crate::error::Error;
use crate::isa::{MAX_DESCRIPTION_BYTES, MAX_PARAM_NAME_BYTES, MAX_PARAMS, PREV, TRIGS};
use crate::program::Program;

/// One declared param.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param<'a> {
    pub name: &'a [u8],
    pub min: i32,
    /// -1: the range ends at the track's length.
    pub max: i32,
    pub default: i32,
    /// 0: a number. Else the value is the place in `choices`.
    pub choice_count: u8,
    /// The names of the choices, each followed by a zero byte.
    pub choices: &'a [u8],
}

#[derive(Clone, Copy)]
pub struct Description<'a> {
    /// Followed by a zero byte in the file.
    pub description: &'a [u8],
    params: [Option<Param<'a>>; MAX_PARAMS],
    pub reads_trigs: bool,
    pub reads_previous: bool,
}

impl<'a> Description<'a> {
    /// The params in declared order.
    pub fn params(&self) -> impl Iterator<Item = Param<'a>> + '_ {
        self.params.iter().copied().flatten()
    }
}

/// Verifies `bytes` as a load does, and reads their declaration.
pub fn describe(bytes: &[u8]) -> Result<Description<'_>, Error> {
    let program = Program::parse(bytes)?;
    let mut text = program.text();
    let description = text.string(MAX_DESCRIPTION_BYTES)?;
    let mut params = [None; MAX_PARAMS];
    for (i, slot) in params.iter_mut().enumerate().take(program.nparams()) {
        // `parse` checked that the text fills its section; a zero byte follows each name
        let name = text.string(MAX_PARAM_NAME_BYTES)?;
        let choice_count = text.byte()?;
        let choices = text.choices(choice_count)?;
        let (min, max, default) = program.param(i);
        *slot = Some(Param {
            name,
            min,
            max,
            default,
            choice_count,
            choices,
        });
    }
    Ok(Description {
        description,
        params,
        reads_trigs: program.uses(TRIGS),
        reads_previous: program.uses(PREV),
    })
}

