//! The checks a file passes before it runs.

use super::Program;
use crate::error::Error;
use crate::isa::*;

impl Program<'_> {
    /// Checks that each range holds its default and the text fills its section.
    pub(super) fn verify_text(&self) -> Result<(), Error> {
        let mut text = self.text();
        text.string(MAX_DESCRIPTION_BYTES)?;
        for i in 0..self.layout.nparams {
            let (min, max, def) = self.param(i);
            text.string(MAX_PARAM_NAME_BYTES)?;
            let count = text.byte()?;
            text.choices(count)?;
            // a choice is the place of a name in the list
            let is_list = count >= 2 && usize::from(count) <= MAX_CHOICES;
            if count != 0 && !(is_list && min == 0 && max == i32::from(count) - 1) {
                return Err(Error::BadFile);
            }
            // a param that ends at the track's length: its minimum must fit a track of one step
            let top = if max == LENGTH_BOUND {
                if min > 1 {
                    return Err(Error::BadFile);
                }
                MAX_LIST as i32
            } else {
                max
            };
            if min > def || def > top {
                return Err(Error::BadFile);
            }
        }
        if text.is_empty() {
            Ok(())
        } else {
            Err(Error::BadFile)
        }
    }

    /// Checks that functions follow each other, end themselves and jump only inside.
    pub(super) fn verify_code(&self) -> Result<(), Error> {
        let mut end_of_previous = 0;
        for f in 0..self.layout.nfuncs {
            let function = self.function(f);
            let end = if f + 1 < self.layout.nfuncs {
                self.function(f + 1).start
            } else {
                self.layout.ncode
            };
            if function.start != end_of_previous
                || end <= function.start
                || end > self.layout.ncode
                || function.nparams > function.nregs
            {
                return Err(Error::BadFile);
            }
            end_of_previous = end;
            if (function.start..end).any(|i| !self.is_valid(i, function.start, end, function.nregs))
            {
                return Err(Error::Verify);
            }
            // execution must not run into the next function
            if !matches!(self.instruction(end - 1).op(), RET | RETV | HALT) {
                return Err(Error::Verify);
            }
        }
        // the entry takes the context argument
        if end_of_previous != self.layout.ncode || self.function(self.layout.entry).nparams != 1 {
            return Err(Error::BadFile);
        }
        Ok(())
    }

    fn is_valid(&self, i: usize, start: usize, end: usize, nregs: usize) -> bool {
        let w = self.instruction(i);
        let (a, b, c) = (w.a(), w.b(), w.c());
        let reg = |r: usize| r < nregs;
        let target = |offset: isize| i as isize + 1 + offset;
        // only FORNEXT jumps back, and it costs budget
        let forward = |offset: isize| offset >= 0 && (target(offset) as usize) < end;
        match w.op() {
            HALT | RETV => true,
            ADD | SUB | MUL | DIV | MOD | MIN | MAX | EQ | NE | LT | LE | IDX | SETIDX | RNGINT
            | HIGHEST => reg(a) && reg(b) && reg(c),
            MOV | NOT | NEG | ABS | LEN | PUSH | NEWI | RNG | COPY => reg(a) && reg(b),
            ADDI | MULI | EQI | NEI | LTI | LEI | GTI | GEI => reg(a) && reg(b),
            DIVI | MODI => reg(a) && reg(b) && c != 0,
            LDI | CTXLEN | CTXPASS | CTXTRACK | PREV | TRIGS | NONE | RET | PUSHI => reg(a),
            LDK => reg(a) && w.bx() < self.layout.nconsts,
            PARAM => reg(a) && b < self.layout.nparams,
            JMP => forward(w.sbx24()),
            JF | JT => reg(a) && forward(w.sbx()),
            FORCHK => reg(a) && reg(a + 1) && forward(w.sbx()),
            FORNEXT => {
                let back = target(w.sbx());
                reg(a) && reg(a + 1) && back >= start as isize && (back as usize) <= i
            }
            CALL => reg(a) && b < self.layout.nfuncs && a + self.function(b).nparams <= nregs,
            _ => false,
        }
    }
}
