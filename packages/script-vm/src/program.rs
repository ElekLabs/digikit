//! A bytecode file: reads its header and checks each instruction once, so runs stay in range.
//! `packages/script-lang/src/file-writer.ts` writes it and describes the layout.

mod verify;

use crate::error::Error;
use crate::instruction::Instruction;
use crate::isa::{MAGIC, MAX_BYTES, MAX_PARAMS, VERSION};

const HEADER: usize = 16;

/// Where the sections of a verified file are.
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    nparams: usize,
    nconsts: usize,
    nfuncs: usize,
    ncode: usize,
    entry: usize,
    param_at: usize,
    const_at: usize,
    code_at: usize,
}

impl Layout {
    pub(crate) const EMPTY: Layout = Layout {
        nparams: 0,
        nconsts: 0,
        nfuncs: 0,
        ncode: 0,
        entry: 0,
        param_at: 0,
        const_at: 0,
        code_at: 0,
    };
}

/// One function: its first word, parameter count and register count.
#[derive(Clone, Copy)]
pub(crate) struct Function {
    pub(crate) start: usize,
    pub(crate) nparams: usize,
    pub(crate) nregs: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Program<'a> {
    bytes: &'a [u8],
    layout: Layout,
}

/// The `N` bytes at `at`, with zeros past the end. A verified file is never read past its end.
/// This form adds no panic code.
fn bytes_at<const N: usize>(b: &[u8], at: usize) -> [u8; N] {
    b.get(at..)
        .and_then(|rest| rest.first_chunk())
        .copied()
        .unwrap_or([0; N])
}

fn be16(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes(bytes_at(b, at)))
}

impl<'a> Program<'a> {
    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Program<'a>, Error> {
        let header_ok = bytes.len() >= HEADER
            && bytes.len() <= MAX_BYTES
            && bytes_at(bytes, 0) == MAGIC
            && bytes_at(bytes, 2) == [VERSION, 0];
        if !header_ok {
            return Err(Error::BadFile);
        }
        let [nparams, nconsts, nfuncs, ncode, entry, nnames] =
            [4, 6, 8, 10, 12, 14].map(|at| be16(bytes, at));
        let param_at = HEADER + 4 * nfuncs;
        let const_at = param_at + (nparams * 6).div_ceil(4) * 4;
        let code_at = const_at + 4 * nconsts;
        let names_at = code_at + 4 * ncode;
        if bytes.len() != names_at + nnames || entry >= nfuncs || nparams > MAX_PARAMS {
            return Err(Error::BadFile);
        }
        let layout = Layout {
            nparams,
            nconsts,
            nfuncs,
            ncode,
            entry,
            param_at,
            const_at,
            code_at,
        };
        let program = Program { bytes, layout };
        program.verify_params(bytes.get(names_at..).ok_or(Error::BadFile)?)?;
        program.verify_code()?;
        Ok(program)
    }

    /// A file that `parse` accepted before, with its layout.
    pub(crate) fn verified(bytes: &'a [u8], layout: Layout) -> Program<'a> {
        Program { bytes, layout }
    }

    pub(crate) fn layout(&self) -> Layout {
        self.layout
    }

    pub(crate) fn nparams(&self) -> usize {
        self.layout.nparams
    }

    /// The names section: for each param, a length byte and the name.
    pub(crate) fn names(&self) -> &'a [u8] {
        let names_at = self.layout.code_at + 4 * self.layout.ncode;
        self.bytes.get(names_at..).unwrap_or(&[])
    }

    /// Does any instruction have the opcode `op`?
    pub(crate) fn uses(&self, op: u8) -> bool {
        (0..self.layout.ncode).any(|i| self.instruction(i).op() == op)
    }

    pub(crate) fn entry(&self) -> usize {
        self.layout.entry
    }

    fn word_at(&self, at: usize) -> u32 {
        // 0 is HALT, so a fetch past the end fails the run
        u32::from_be_bytes(bytes_at(self.bytes, at))
    }

    #[inline(always)]
    pub(crate) fn instruction(&self, i: usize) -> Instruction {
        Instruction(self.word_at(self.layout.code_at + 4 * i))
    }

    pub(crate) fn constant(&self, i: usize) -> i32 {
        self.word_at(self.layout.const_at + 4 * i) as i32
    }

    pub(crate) fn function(&self, i: usize) -> Function {
        let at = HEADER + 4 * i;
        Function {
            start: be16(self.bytes, at),
            nparams: usize::from(u8::from_be_bytes(bytes_at(self.bytes, at + 2))),
            nregs: usize::from(u8::from_be_bytes(bytes_at(self.bytes, at + 3))),
        }
    }

    /// The range and default of param `i`.
    pub(crate) fn param(&self, i: usize) -> (i32, i32, i32) {
        let value =
            |k: usize| be16(self.bytes, self.layout.param_at + 6 * i + 2 * k) as u16 as i16 as i32;
        (value(0), value(1), value(2))
    }
}

#[cfg(test)]
mod tests;
