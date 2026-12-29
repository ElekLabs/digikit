//! The checks a file passes before it runs.

use super::Program;
use crate::error::Error;
use crate::isa::*;

impl Program<'_> {
    /// Each range holds its default, and the names fill their section exactly.
    pub(super) fn verify_params(&self, mut names: &[u8]) -> Result<(), Error> {
        for i in 0..self.at.nparams {
            let (min, max, def) = self.param(i);
            let (&len, rest) = names.split_first().ok_or(Error::BadFile)?;
            if min > def || def > max || usize::from(len) > MAX_PARAM_NAME_BYTES {
                return Err(Error::BadFile);
            }
            names = rest.get(usize::from(len)..).ok_or(Error::BadFile)?;
        }
        if names.is_empty() {
            Ok(())
        } else {
            Err(Error::BadFile)
        }
    }

    /// The functions follow each other to the end of the code, each ends itself, and every instruction stays inside it.
    pub(super) fn verify_code(&self) -> Result<(), Error> {
        let mut end_of_previous = 0;
        for f in 0..self.at.nfuncs {
            let function = self.function(f);
            let end = if f + 1 < self.at.nfuncs {
                self.function(f + 1).start
            } else {
                self.at.ncode
            };
            if function.start != end_of_previous
                || end <= function.start
                || end > self.at.ncode
                || function.nparams > function.nregs
            {
                return Err(Error::BadFile);
            }
            end_of_previous = end;
            if (function.start..end).any(|i| !self.is_valid(i, function.start, end, function.nregs))
            {
                return Err(Error::Verify);
            }
            // control cannot run off into the next function
            if !matches!(self.instruction(end - 1).op(), RET | RETV | HALT) {
                return Err(Error::Verify);
            }
        }
        // the entry takes the context
        if end_of_previous != self.at.ncode || self.function(self.at.entry).nparams != 1 {
            return Err(Error::BadFile);
        }
        Ok(())
    }

    fn is_valid(&self, i: usize, start: usize, end: usize, nregs: usize) -> bool {
        let w = self.instruction(i);
        let (a, b, c) = (w.a(), w.b(), w.c());
        let reg = |r: usize| r < nregs;
        let target = |offset: isize| i as isize + 1 + offset;
        // only FORNEXT goes back, and the interpreter charges it
        let forward = |offset: isize| offset >= 0 && (target(offset) as usize) < end;
        match w.op() {
            HALT | RETV => true,
            ADD | SUB | MUL | DIV | MOD | MIN | MAX | EQ | NE | LT | LE | IDX | SETIDX | RNGINT => {
                reg(a) && reg(b) && reg(c)
            }
            MOV | NOT | NEG | ABS | LEN | PUSH | NEWI | RNG | COPY => reg(a) && reg(b),
            ADDI | MULI | EQI | NEI | LTI | LEI | GTI | GEI => reg(a) && reg(b),
            DIVI | MODI => reg(a) && reg(b) && c != 0,
            LDI | CTXLEN | CTXPASS | CTXTRACK | PREV | TRIGS | NONE | RET | PUSHI => reg(a),
            LDK => reg(a) && w.bx() < self.at.nconsts,
            PARAM => reg(a) && b < self.at.nparams,
            JMP => forward(w.sbx24()),
            JF | JT => reg(a) && forward(w.sbx()),
            FORCHK => reg(a) && reg(a + 1) && forward(w.sbx()),
            FORNEXT => {
                let back = target(w.sbx());
                reg(a) && reg(a + 1) && back >= start as isize && (back as usize) <= i
            }
            CALL => reg(a) && b < self.at.nfuncs && a + self.function(b).nparams <= nregs,
            _ => false,
        }
    }
}
