//! A bytecode file: its header read and every instruction checked once, so that running it never reads out of range.
//! `packages/script-lang/src/file-writer.ts` writes it; its comment gives the layout.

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

/// A function of a program: its first word, its parameters and the registers it uses.
#[derive(Clone, Copy)]
pub(crate) struct Function {
    pub(crate) start: usize,
    pub(crate) nparams: usize,
    pub(crate) nregs: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Program<'a> {
    bytes: &'a [u8],
    at: Layout,
}

fn be16(b: &[u8], at: usize) -> usize {
    ((b[at] as usize) << 8) | b[at + 1] as usize
}

impl<'a> Program<'a> {
    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Program<'a>, Error> {
        let header_ok = bytes.len() >= HEADER
            && bytes.len() <= MAX_BYTES
            && bytes[..2] == MAGIC
            && bytes[2] == VERSION
            && bytes[3] == 0;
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
        let at = Layout {
            nparams,
            nconsts,
            nfuncs,
            ncode,
            entry,
            param_at,
            const_at,
            code_at,
        };
        let program = Program { bytes, at };
        program.verify_params(&bytes[names_at..])?;
        program.verify_code()?;
        Ok(program)
    }

    /// The bytes and layout of a file that `parse` accepted before.
    pub(crate) fn verified(bytes: &'a [u8], at: Layout) -> Program<'a> {
        Program { bytes, at }
    }

    pub(crate) fn layout(&self) -> Layout {
        self.at
    }

    pub(crate) fn nparams(&self) -> usize {
        self.at.nparams
    }

    pub(crate) fn entry(&self) -> usize {
        self.at.entry
    }

    fn word_at(&self, at: usize) -> u32 {
        // one bounds check for the four bytes: every instruction is fetched through here
        let word: &[u8; 4] = self.bytes[at..at + 4].try_into().unwrap();
        u32::from_be_bytes(*word)
    }

    #[inline(always)]
    pub(crate) fn instruction(&self, i: usize) -> Instruction {
        Instruction(self.word_at(self.at.code_at + 4 * i))
    }

    pub(crate) fn constant(&self, i: usize) -> i32 {
        self.word_at(self.at.const_at + 4 * i) as i32
    }

    pub(crate) fn function(&self, i: usize) -> Function {
        let at = HEADER + 4 * i;
        Function {
            start: be16(self.bytes, at),
            nparams: self.bytes[at + 2] as usize,
            nregs: self.bytes[at + 3] as usize,
        }
    }

    /// The range and default of param `i`.
    pub(crate) fn param(&self, i: usize) -> (i32, i32, i32) {
        let value =
            |k: usize| be16(self.bytes, self.at.param_at + 6 * i + 2 * k) as u16 as i16 as i32;
        (value(0), value(1), value(2))
    }
}

#[cfg(test)]
mod tests;
