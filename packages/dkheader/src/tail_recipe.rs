//! `TailRecipe`: how the runtime builds the tail of a relay site from the live firmware (docs/plans/site-relay.md, "Tail recipe").
//!
//! The port file holds no firmware bytes. A relay site's tail is an ordered list of steps made of offsets and addresses only; the runtime writes the bytes into the pool entry when it
//! claims the site, after the stock check of the live site:
//!
//! | Step | Emits |
//! | --- | --- |
//! | `Copy { offset, len }` | `len` bytes of the displaced instructions of the live site, from byte `offset` |
//! | `JsrAbs { target }` | `jsr abs.l` (`4EB9 <target>`) |
//! | `JmpAbs { target }` | `jmp abs.l` (`4EF9 <target>`) |
//!
//! After the last step the runtime adds `jmp.l` to the first byte behind the site, unless the last step is a `JmpAbs` (which never returns). `resume` is the byte offset in the built tail
//! where a `Consumed` action continues (0 for a site that does not consume: the start). `patchkit` decides the steps (`Relocator`); this file is the one place that knows the item layout
//! and the built size.

use crate::table::HeaderError;

/// Most steps of a recipe. A site covers 6 to 11 bytes of whole instructions of at least 2 bytes, so it has at most 3; the packed item has room for 4.
pub const TAIL_STEPS_MAX: usize = 4;
/// Most bytes of a built tail: what a relay pool entry of `RELAY_ENTRY_BYTES` holds behind its 48 bytes of thunk and descriptor (`RelayEntry::TAIL` in the core).
pub const TAIL_MAX: usize = crate::RELAY_ENTRY_BYTES as usize - 48;
/// Bytes of one packed step: u8 kind, u8 offset, u8 length, u8 0, u32 target (0 for a copy).
pub const TAIL_STEP_BYTES: usize = 8;
/// Bytes of one `TAILS` item: u32 site hash, u16 resume offset, u8 step count, u8 0, then [`TAIL_STEPS_MAX`] steps (the unused ones 0).
pub const TAIL_BYTES: usize = 8 + TAIL_STEPS_MAX * TAIL_STEP_BYTES;
/// Bytes of `jsr abs.l`, `jmp abs.l`.
const JUMP_BYTES: usize = 6;

const KIND_COPY: u8 = 0;
const KIND_JSR: u8 = 1;
const KIND_JMP: u8 = 2;

/// One step of a [`TailRecipe`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailStep {
    /// `len` (at least 1) bytes of the live site, from byte `offset` of its displaced instructions.
    Copy { offset: u8, len: u8 },
    /// `jsr abs.l target`.
    JsrAbs(u32),
    /// `jmp abs.l target`.
    JmpAbs(u32),
}

/// The tail of one relay site, as steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailRecipe {
    steps: [TailStep; TAIL_STEPS_MAX],
    count: u8,
    resume: u16,
}

impl TailRecipe {
    /// The recipe of `steps` (1 to [`TAIL_STEPS_MAX`]) whose `Consumed` action resumes at byte `resume` of the built tail. `Count` for no step, too many steps, an empty copy, a built
    /// tail above [`TAIL_MAX`] or a resume offset behind its end.
    pub fn new(steps: &[TailStep], resume: u16) -> Result<TailRecipe, HeaderError> {
        if steps.is_empty() || steps.len() > TAIL_STEPS_MAX {
            return Err(HeaderError::Count);
        }
        let mut r = TailRecipe {
            steps: [TailStep::JmpAbs(0); TAIL_STEPS_MAX],
            count: steps.len() as u8,
            resume,
        };
        r.steps[..steps.len()].copy_from_slice(steps);
        let ok = !steps
            .iter()
            .any(|s| matches!(s, TailStep::Copy { len: 0, .. }))
            && r.built_len() <= TAIL_MAX
            && usize::from(resume) <= r.built_len();
        if ok {
            Ok(r)
        } else {
            Err(HeaderError::Count)
        }
    }

    /// The steps, in order.
    pub fn steps(&self) -> &[TailStep] {
        &self.steps[..usize::from(self.count)]
    }

    /// The byte offset in the built tail where a `Consumed` action continues (0: the start).
    pub fn resume(&self) -> u16 {
        self.resume
    }

    /// Bytes of the built tail: the steps and the jump back behind the site, which is left out after a last `JmpAbs`.
    pub fn built_len(&self) -> usize {
        let mut n = 0;
        for s in self.steps() {
            n += match *s {
                TailStep::Copy { len, .. } => usize::from(len),
                _ => JUMP_BYTES,
            };
        }
        if self.falls_through() {
            n += JUMP_BYTES;
        }
        n
    }

    /// Whether the runtime adds the jump back behind the site: unless the last step is a `JmpAbs`.
    pub fn falls_through(&self) -> bool {
        !matches!(self.steps().last(), Some(TailStep::JmpAbs(_)))
    }

    /// How many bytes of the site's displaced instructions the copy steps read: the site must be at least this long.
    pub fn reads(&self) -> usize {
        let mut n = 0;
        for s in self.steps() {
            if let TailStep::Copy { offset, len } = *s {
                n = n.max(usize::from(offset) + usize::from(len));
            }
        }
        n
    }

    /// Pack into `out`, the `TAIL_BYTES - 4` bytes of an item behind its hash.
    pub(crate) fn write(&self, out: &mut [u8]) {
        out[0..2].copy_from_slice(&self.resume.to_be_bytes());
        out[2] = self.count;
        out[3] = 0;
        for (i, s) in self.steps().iter().enumerate() {
            let b = &mut out[4 + i * TAIL_STEP_BYTES..4 + (i + 1) * TAIL_STEP_BYTES];
            let (kind, offset, len, target) = match *s {
                TailStep::Copy { offset, len } => (KIND_COPY, offset, len, 0),
                TailStep::JsrAbs(t) => (KIND_JSR, 0, 0, t),
                TailStep::JmpAbs(t) => (KIND_JMP, 0, 0, t),
            };
            b[..4].copy_from_slice(&[kind, offset, len, 0]);
            b[4..8].copy_from_slice(&target.to_be_bytes());
        }
    }

    /// Unpack what [`write`](Self::write) packed (`c` is the item behind its hash); `None` for a malformed one: an unknown kind, non-zero padding or a recipe `new` refuses.
    pub(crate) fn read(c: &[u8]) -> Option<TailRecipe> {
        let count = usize::from(*c.get(2)?);
        if count > TAIL_STEPS_MAX || *c.get(3)? != 0 {
            return None;
        }
        let mut steps = [TailStep::JmpAbs(0); TAIL_STEPS_MAX];
        for (i, s) in steps.iter_mut().enumerate().take(count) {
            let b = c.get(4 + i * TAIL_STEP_BYTES..4 + (i + 1) * TAIL_STEP_BYTES)?;
            let target = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
            *s = match (b[0], b[3]) {
                (KIND_COPY, 0) if target == 0 => TailStep::Copy {
                    offset: b[1],
                    len: b[2],
                },
                (KIND_JSR, 0) if b[1] == 0 && b[2] == 0 => TailStep::JsrAbs(target),
                (KIND_JMP, 0) if b[1] == 0 && b[2] == 0 => TailStep::JmpAbs(target),
                _ => return None,
            };
        }
        TailRecipe::new(&steps[..count], u16::from_be_bytes([c[0], c[1]])).ok()
    }
}

#[cfg(test)]
mod tests;
