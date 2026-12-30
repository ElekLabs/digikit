//! Runs one verified program on a register machine with fixed memory.
//! The budget is one unit per loop turn and call, so a runaway loop needs no instruction counter.
//! A run can be split into steps with the same result.

use crate::error::Error;
use crate::inputs::{Inputs, Mask};
use crate::isa::*;
use crate::memory::Memory;
use crate::program::Program;

/// The state of a run between two steps.
#[derive(Clone, Copy)]
struct Cursor {
    inputs: Inputs,
    pc: usize,
    bp: usize,
    depth: usize,
    /// Units left of the run's budget.
    budget: usize,
}

impl Cursor {
    const IDLE: Cursor = Cursor {
        inputs: Inputs::new(0, 0),
        pc: 0,
        bp: 0,
        depth: 0,
        budget: 0,
    };
}

pub(crate) struct Interpreter {
    memory: Memory,
    stack: [i32; STACK_WORDS],
    calls: [(u16, u16); CALL_DEPTH],
    params: [i32; MAX_PARAMS],
    /// The state of the current run. Valid only while `running` is true.
    cursor: Cursor,
    /// A separate flag, not `Option<Cursor>`: a new interpreter is then all zeros, in bss.
    running: bool,
}

impl Interpreter {
    pub(crate) const fn new() -> Interpreter {
        Interpreter {
            memory: Memory::new(),
            stack: [0; STACK_WORDS],
            calls: [(0, 0); CALL_DEPTH],
            params: [0; MAX_PARAMS],
            cursor: Cursor::IDLE,
            running: false,
        }
    }

    /// Drops the current run.
    pub(crate) fn stop(&mut self) {
        self.running = false;
    }

    /// Starts a run of `program`. An unfinished run is dropped.
    pub(crate) fn start(&mut self, program: &Program, inputs: &Inputs) -> Result<(), Error> {
        self.running = false;
        // a hand-made file can read an unwritten register; clear the stack so results depend only
        // on inputs
        self.stack.fill(0);
        for (i, value) in self.params.iter_mut().enumerate().take(program.nparams()) {
            let (min, max, def) = program.param(i);
            let top = if max == LENGTH_BOUND {
                inputs.length() as i32
            } else {
                max
            };
            // not `clamp`: a track with no steps has a maximum below the minimum
            *value = inputs.param(i).unwrap_or(def).min(top).max(min);
        }
        self.memory
            .start(inputs.length(), inputs.previous_mask(), inputs.trig_mask())?;
        self.cursor = Cursor {
            inputs: *inputs,
            pc: program.function(program.entry()).start,
            bp: 0,
            depth: 0,
            budget: BUDGET,
        };
        self.running = true;
        Ok(())
    }

    /// Runs until the entry function returns or `units` more budget units are used.
    /// The last instruction can use more than the remaining units.
    /// `Some`: the steps below the track's length. `None`: call again. An error ends the run.
    pub(crate) fn step(&mut self, program: &Program, units: usize) -> Result<Option<Mask>, Error> {
        if !self.running {
            return Err(Error::Empty);
        }
        // every end of a run clears `running`
        self.running = false;
        let mut cursor = self.cursor;
        let Some(result) = self.execute(program, &mut cursor, units)? else {
            self.cursor = cursor;
            self.running = true;
            return Ok(None);
        };
        self.memory.mask(result, cursor.inputs.length()).map(Some)
    }

    /// Runs from `cursor`. Returns the entry function's list handle, or `None` when `units` are
    /// used.
    fn execute(
        &mut self,
        program: &Program,
        cursor: &mut Cursor,
        units: usize,
    ) -> Result<Option<i32>, Error> {
        let inputs = &cursor.inputs;
        let mut pc = cursor.pc;
        let mut bp = cursor.bp;
        let mut depth = cursor.depth;
        let mut budget = cursor.budget;
        let floor = budget.saturating_sub(units.max(1));
        let mut used_up = false;
        loop {
            if used_up {
                (cursor.pc, cursor.bp, cursor.depth) = (pc, bp, depth);
                cursor.budget = budget;
                return Ok(None);
            }
            let w = program.instruction(pc);
            pc += 1;
            // the verifier keeps register operands in the function, and CALL keeps functions in the
            // stack
            let (a, b, c) = (reg(bp + w.a()), reg(bp + w.b()), reg(bp + w.c()));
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
                    if s[a] >= s[reg(a + 1)] {
                        pc = pc.wrapping_add_signed(w.sbx());
                    }
                }
                FORNEXT => {
                    s[a] = s[a].wrapping_add(1);
                    if s[a] < s[reg(a + 1)] {
                        used_up = charge(&mut budget, floor, 1)?;
                        pc = pc.wrapping_add_signed(w.sbx());
                    }
                }
                CALL => {
                    used_up = charge(&mut budget, floor, 1)?;
                    let callee = program.function(w.b());
                    if depth == CALL_DEPTH || a + callee.nregs > STACK_WORDS {
                        return Err(Error::Memory);
                    }
                    *self.calls.get_mut(depth).ok_or(Error::Memory)? = (pc as u16, bp as u16);
                    depth += 1;
                    bp = a;
                    pc = callee.start;
                }
                RET | RETV => {
                    if w.op() == RET {
                        s[reg(bp)] = s[a];
                    }
                    if depth == 0 {
                        return Ok(Some(s[0]));
                    }
                    depth -= 1;
                    let &(back, frame) = self.calls.get(depth).ok_or(Error::Memory)?;
                    pc = back as usize;
                    bp = frame as usize;
                }
                IDX => s[a] = self.memory.get(s[b], s[c])?,
                SETIDX => self.memory.set(s[a], s[b], s[c])?,
                LEN => s[a] = self.memory.len(s[b])?,
                PUSH => self.memory.push(s[a], s[b])?,
                PUSHI => self.memory.push(s[a], w.sbx() as i32)?,
                COPY => s[a] = self.memory.copy(s[b])?,
                HIGHEST => {
                    used_up = charge(&mut budget, floor, self.memory.len(s[c])? as usize)?;
                    s[a] = self.memory.highest(s[b], s[c], s[a])?;
                }
                NONE => {
                    let length = inputs.length() as i32;
                    s[a] = self.memory.new_list(length, length)?;
                }
                NEWI => s[a] = self.memory.new_list(0, s[b])?,
                PARAM => s[a] = self.params[w.b() % MAX_PARAMS],
                CTXLEN => s[a] = inputs.length() as i32,
                CTXPASS => s[a] = inputs.number(),
                CTXTRACK => s[a] = inputs.track_number(),
                PREV => s[a] = self.memory.previous(),
                TRIGS => s[a] = self.memory.trigs(),
                RNG => s[a] = self.memory.new_random(s[b])?,
                RNGINT => s[a] = self.memory.random(s[b], s[c])?,
                _ => return Err(Error::Verify), // HALT: the function ran past its end
            }
        }
    }
}

/// Register `r` of the stack. The caller keeps it in range; the remainder avoids panic code.
fn reg(r: usize) -> usize {
    r % STACK_WORDS
}

/// Takes `units` from the budget. Returns true at `floor`, the end of this step.
fn charge(budget: &mut usize, floor: usize, units: usize) -> Result<bool, Error> {
    *budget = budget.checked_sub(units).ok_or(Error::Budget)?;
    Ok(*budget <= floor)
}

#[cfg(test)]
mod tests;
