//! What a bytecode file declares, for a host that shows its params before a run.

use crate::error::Error;
use crate::isa::{MAX_PARAMS, PREV, TRIGS};
use crate::program::Program;

/// One declared param.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param<'a> {
    pub name: &'a [u8],
    pub min: i32,
    /// -1: the range ends at the track's length.
    pub max: i32,
    pub default: i32,
}

#[derive(Clone, Copy)]
pub struct Description<'a> {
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
    let mut names = program.names();
    let mut params = [None; MAX_PARAMS];
    for (i, slot) in params.iter_mut().enumerate().take(program.nparams()) {
        // `parse` checked that the names fill their section
        let (&len, rest) = names.split_first().ok_or(Error::BadFile)?;
        let (name, rest) = rest.split_at_checked(len.into()).ok_or(Error::BadFile)?;
        let (min, max, default) = program.param(i);
        *slot = Some(Param {
            name,
            min,
            max,
            default,
        });
        names = rest;
    }
    Ok(Description {
        params,
        reads_trigs: program.uses(TRIGS),
        reads_previous: program.uses(PREV),
    })
}

