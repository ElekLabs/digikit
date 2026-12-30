//! One run of a verified program: a register machine over fixed memory. The budget is one unit per loop turn and call, so a runaway
//! needs no per-instruction counter.

use crate::error::Error;
use crate::inputs::{Inputs, Mask};
use crate::isa::*;
use crate::memory::Memory;
use crate::program::Program;

pub(crate) struct Interpreter {
    memory: Memory,
    stack: [i32; STACK_WORDS],
    calls: [(u16, u16); CALL_DEPTH],
    params: [i32; MAX_PARAMS],
}

impl Interpreter {
    pub(crate) const fn new() -> Interpreter {
        Interpreter {
            memory: Memory::new(),
            stack: [0; STACK_WORDS],
            calls: [(0, 0); CALL_DEPTH],
            params: [0; MAX_PARAMS],
        }
    }

    /// The result's steps below the track's length; the bits above it are clear.
    pub(crate) fn run(&mut self, program: &Program, inputs: &Inputs) -> Result<Mask, Error> {
        // a hand-made file may read a register it never wrote: a run depends only on the script and its inputs
        self.stack.fill(0);
        for i in 0..program.nparams() {
            let (min, max, def) = program.param(i);
            self.params[i] = inputs.param(i).unwrap_or(def).clamp(min, max);
        }
        self.memory
            .start(inputs.length(), inputs.previous_mask(), inputs.trig_mask())?;
        let result = self.execute(program, inputs)?;
        self.memory.mask(result, inputs.length())
    }

    /// Runs the entry function; the value is the handle it returned.
    fn execute(&mut self, program: &Program, inputs: &Inputs) -> Result<i32, Error> {
        let entry = program.function(program.entry());
        let mut pc = entry.start;
        let mut bp = 0usize;
        let mut depth = 0usize;
        let mut budget = BUDGET;
        let mut charge = || {
            budget = budget.checked_sub(1).ok_or(Error::Budget)?;
            Ok(())
        };
        self.stack[0] = 0; // the ctx argument: a value that nothing reads
        loop {
            let w = program.instruction(pc);
            pc += 1;
            // the verifier keeps every register operand below the function's registers, and CALL keeps those inside the stack
            let (a, b, c) = (bp + w.a(), bp + w.b(), bp + w.c());
            let s = &mut self.stack;
            match w.op() {
                MOV => s[a] = s[b],
                LDI => s[a] = w.sbx() as i32,
                LDK => s[a] = program.constant(w.bx()),
                ADD => s[a] = s[b].wrapping_add(s[c]),
                SUB => s[a] = s[b].wrapping_sub(s[c]),
                MUL => s[a] = s[b].wrapping_mul(s[c]),
                DIV | MOD if s[c] == 0 => return Err(Error::DivideByZero),
                DIV => s[a] = s[b].wrapping_div(s[c]),
                MOD => s[a] = s[b].wrapping_rem(s[c]),
                ADDI => s[a] = s[b].wrapping_add(w.sc()),
                MULI => s[a] = s[b].wrapping_mul(w.sc()),
                DIVI => s[a] = s[b].wrapping_div(w.sc()),
                MODI => s[a] = s[b].wrapping_rem(w.sc()),
                EQ => s[a] = (s[b] == s[c]) as i32,
                NE => s[a] = (s[b] != s[c]) as i32,
                LT => s[a] = (s[b] < s[c]) as i32,
                LE => s[a] = (s[b] <= s[c]) as i32,
                EQI => s[a] = (s[b] == w.sc()) as i32,
                NEI => s[a] = (s[b] != w.sc()) as i32,
                LTI => s[a] = (s[b] < w.sc()) as i32,
                LEI => s[a] = (s[b] <= w.sc()) as i32,
                GTI => s[a] = (s[b] > w.sc()) as i32,
                GEI => s[a] = (s[b] >= w.sc()) as i32,
                NOT => s[a] = (s[b] == 0) as i32,
                NEG => s[a] = s[b].wrapping_neg(),
                MIN => s[a] = s[b].min(s[c]),
                MAX => s[a] = s[b].max(s[c]),
                ABS => s[a] = s[b].wrapping_abs(),
                JMP => pc = pc.wrapping_add_signed(w.sbx24()),
                JF => {
                    if s[a] == 0 {
                        pc = pc.wrapping_add_signed(w.sbx());
                    }
                }
                JT => {
                    if s[a] != 0 {
                        pc = pc.wrapping_add_signed(w.sbx());
                    }
                }
                FORCHK => {
                    if s[a] >= s[a + 1] {
                        pc = pc.wrapping_add_signed(w.sbx());
                    }
                }
                FORNEXT => {
                    s[a] = s[a].wrapping_add(1);
                    if s[a] < s[a + 1] {
                        charge()?;
                        pc = pc.wrapping_add_signed(w.sbx());
                    }
                }
                CALL => {
                    charge()?;
                    let callee = program.function(w.b());
                    if depth == CALL_DEPTH || a + callee.nregs > STACK_WORDS {
                        return Err(Error::Memory);
                    }
                    self.calls[depth] = (pc as u16, bp as u16);
                    depth += 1;
                    bp = a;
                    pc = callee.start;
                }
                RET | RETV => {
                    if w.op() == RET {
                        s[bp] = s[a];
                    }
                    if depth == 0 {
                        return Ok(s[0]);
                    }
                    depth -= 1;
                    let (back, frame) = self.calls[depth];
                    pc = back as usize;
                    bp = frame as usize;
                }
                IDX => s[a] = self.memory.get(s[b], s[c])?,
                SETIDX => self.memory.set(s[a], s[b], s[c])?,
                LEN => s[a] = self.memory.len(s[b])?,
                PUSH => self.memory.push(s[a], s[b])?,
                PUSHI => self.memory.push(s[a], w.sbx() as i32)?,
                COPY => s[a] = self.memory.copy(s[b])?,
                NONE => {
                    let length = inputs.length() as i32;
                    s[a] = self.memory.new_list(length, length)?;
                }
                NEWI => s[a] = self.memory.new_list(0, s[b])?,
                PARAM => s[a] = self.params[w.b()],
                CTXLEN => s[a] = inputs.length() as i32,
                CTXPASS => s[a] = inputs.number(),
                CTXTRACK => s[a] = inputs.track_number(),
                PREV => s[a] = self.memory.previous(),
                TRIGS => s[a] = self.memory.trigs(),
                RNG => s[a] = self.memory.new_random(s[b])?,
                RNGINT => s[a] = self.memory.random(s[b], s[c])?,
                _ => return Err(Error::Verify), // HALT: a function that ran off its statements
            }
        }
    }
}

#[cfg(test)]
mod tests;
