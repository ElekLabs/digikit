//! `Relocator`: the one owner of what a displaced instruction becomes when it runs somewhere else than its site.
//!
//! A hook site is patched with `jmp.l`, so the whole instructions the jump covers (the displaced instructions, [`CfSite`]) have to run from elsewhere. Which of them can, and what each
//! becomes, is decided once, here ([`Relocator::classify`]); the two uses differ only in what they write down:
//!
//! - [`Relocator::bytes_at`] and [`Relocator::insn_at`]: the bytes at a flash address, at patch time (a `before` hook tail, a stub). PC-relative operands become `abs.l`, a branch its
//!   32-bit form.
//! - [`Relocator::recipe`]: the [`TailRecipe`] of a relay site, in the port file (docs/plans/site-relay.md, "Tail recipe"). The port holds no firmware bytes, so only the closed set that
//!   a recipe can say is allowed (copy the displaced bytes as they are, `jsr abs.l`, `jmp abs.l`):
//!
//! | Displaced instruction | Becomes in a recipe |
//! | --- | --- |
//! | no dependence on the PC | `Copy` of its bytes (merged with a neighbour) |
//! | `jsr (d16,pc)`, `bsr.b`, `bsr.w`, `bsr.l` | `JsrAbs` |
//! | `bra.b`, `bra.w`, `bra.l` | `JmpAbs` |
//!
//! Every other instruction that reads the PC (`Bcc`, `(d16,pc)` operands of `lea`, `pea`, `move`, `jmp` and the rest) is refused with its address: a conditional branch has no absolute
//! form, and the others would need their bytes re-encoded. A recipe too long for a pool entry is refused by [`TailRecipe::new`] (it cannot happen for a real site: 6 to 11 bytes of instructions are at most three). The runtime adds the jump back behind the site
//! unless the last step is a `JmpAbs`.

use crate::error::*;
use crate::prim::{CF_JMP_L, CfSite, DispInsn};
use coldfire::{Ea, Form, Operand};
use dkheader::{TailRecipe, TailStep};

/// What one displaced instruction needs to run elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moved {
    /// No dependence on the PC: the bytes run as they are.
    Plain,
    /// A `(d16,PC)` operand whose word is at byte `pos` of the instruction; `target` is the address it names.
    Operand { pos: usize, target: u32 },
    /// A relative branch (`bra`, `bsr` or `Bcc`) to `target`.
    Branch { target: u32 },
}

/// The relocator of one site.
pub struct Relocator<'a> {
    site: &'a CfSite,
}

impl<'a> Relocator<'a> {
    pub fn new(site: &'a CfSite) -> Relocator<'a> {
        Relocator { site }
    }

    /// The decision for one instruction, or the refusal naming it: `(d8,PC,Xn)` has no re-encoding, a `(d16,PC)` in a form other than the standard EA field and a PC-relative
    /// transfer other than `bra`, `bsr` and `Bcc` cannot be moved either.
    fn classify(d: &DispInsn) -> Result<Moved> {
        let ops = d.insn.operands();
        if ops
            .iter()
            .any(|o| matches!(o, Operand::Ea(Ea::PcIdx { .. })))
        {
            return Err(err!(
                "displaced instruction at {:#x} ({}) uses (d8,PC,Xn): refused",
                d.addr,
                d.insn
            ));
        }
        for op in ops.iter() {
            match op {
                Operand::Ea(Ea::PcDisp { base, d16 }) => {
                    let w0 = u16::from_be_bytes([d.raw[0], d.raw[1]]);
                    let pos = (*base as u64).wrapping_sub(d.addr) as usize;
                    if w0 & 0x3f != 0x3a || pos < 2 || pos.saturating_add(2) > d.raw.len() {
                        return Err(err!(
                            "displaced instruction at {:#x} ({}) has a PC-relative operand in a form patchkit cannot re-encode",
                            d.addr,
                            d.insn
                        ));
                    }
                    let target = (*base as i64 + *d16 as i64) as u32;
                    return Ok(Moved::Operand { pos, target });
                }
                Operand::Target(t) => {
                    if !matches!(d.insn.form, Form::Bra | Form::Bsr | Form::Bcc) {
                        return Err(err!(
                            "displaced instruction at {:#x} ({}) is a PC-relative branch patchkit cannot re-encode",
                            d.addr,
                            d.insn
                        ));
                    }
                    return Ok(Moved::Branch { target: *t });
                }
                _ => {}
            }
        }
        Ok(Moved::Plain)
    }

    /// One displaced instruction re-encoded to run at `new_addr`: position independent ones are copied, `(d16,PC)` becomes `abs.l` (the same target) and a branch its 32-bit form.
    pub fn insn_at(d: &DispInsn, new_addr: u64) -> Result<Vec<u8>> {
        Ok(match Self::classify(d)? {
            Moved::Plain => d.raw.clone(),
            Moved::Operand { pos, target } => {
                let w0 = u16::from_be_bytes([d.raw[0], d.raw[1]]);
                let mut out = d.raw.clone();
                out[0..2].copy_from_slice(&((w0 & !0x3f) | 0x39).to_be_bytes());
                out.splice(pos..pos + 2, target.to_be_bytes());
                out
            }
            Moved::Branch { target } => {
                let disp = i64::from(target) - (new_addr as i64 + 2);
                if disp < i32::MIN as i64 || disp > i32::MAX as i64 {
                    return Err(err!(
                        "displaced branch at {:#x}: target {target:#x} is out of 32-bit range from {new_addr:#x}",
                        d.addr
                    ));
                }
                let mut out = vec![d.raw[0], 0xff];
                out.extend_from_slice(&(disp as i32).to_be_bytes());
                out
            }
        })
    }

    /// `hook.<anchor>.tail`: the displaced instructions as they run at `base`, then `jmp.l ret`.
    pub fn bytes_at(&self, base: u64, ret: u64) -> Result<Vec<u8>> {
        let mut out: Vec<u8> = vec![];
        for d in &self.site.insns {
            out.extend(Self::insn_at(d, base + out.len() as u64)?);
        }
        out.extend_from_slice(&CF_JMP_L.to_be_bytes());
        out.extend_from_slice(&(ret as u32).to_be_bytes());
        Ok(out)
    }

    /// The recipe of a relay site. `consumes`: the first displaced instruction must be a call, and a `Consumed` action resumes right behind it as if the call had returned; any other
    /// relay site resumes at the start of its tail (a `Consumed` action there behaves as `Continue`).
    pub fn recipe(&self, consumes: bool) -> Result<TailRecipe> {
        let mut steps: Vec<TailStep> = vec![];
        let mut built = 0usize;
        let mut resume = None;
        for (i, d) in self.site.insns.iter().enumerate() {
            let (step, len, call) = self.step_of(d)?;
            match (step, steps.last_mut()) {
                (TailStep::Copy { len: add, .. }, Some(TailStep::Copy { offset, len: have }))
                    if usize::from(*offset) + usize::from(*have) == self.offset_of(d) =>
                {
                    *have += add;
                }
                _ => steps.push(step),
            }
            built += len;
            if i == 0 && call {
                resume = Some(built as u16);
            }
        }
        let resume = match (consumes, resume) {
            (true, Some(r)) => r,
            (true, None) => {
                return Err(err!(
                    "`consumes = true` needs the first displaced instruction to be a call (jsr or bsr)"
                ));
            }
            (false, _) => 0,
        };
        TailRecipe::new(&steps, resume).map_err(|_| {
            err!(
                "the tail of the site at {:#x} has {} step(s) and {built} bytes before the jump back; a recipe takes at most {} steps and {} bytes in all",
                self.site.addr,
                steps.len(),
                dkheader::TAIL_STEPS_MAX,
                dkheader::TAIL_MAX
            )
        })
    }

    /// The offset of `d` in the displaced bytes of the site.
    fn offset_of(&self, d: &DispInsn) -> usize {
        (d.addr - self.site.addr) as usize
    }

    /// The recipe step of one instruction, its built length and whether it is a call.
    fn step_of(&self, d: &DispInsn) -> Result<(TailStep, usize, bool)> {
        let copy = |call| {
            (
                TailStep::Copy {
                    offset: self.offset_of(d) as u8,
                    len: d.raw.len() as u8,
                },
                d.raw.len(),
                call,
            )
        };
        let moved = Self::classify(d)?;
        Ok(match (d.insn.form, moved) {
            (Form::Bra, Moved::Branch { target }) => (TailStep::JmpAbs(target), 6, false),
            (Form::Bsr, Moved::Branch { target }) => (TailStep::JsrAbs(target), 6, true),
            (Form::Jsr, Moved::Operand { target, .. }) => (TailStep::JsrAbs(target), 6, true),
            (Form::Jsr, Moved::Plain) => copy(true),
            (_, Moved::Plain) => copy(false),
            (_, Moved::Branch { .. }) => {
                return Err(Self::refusal(
                    d,
                    "a PC-relative branch with no absolute form",
                ));
            }
            (_, Moved::Operand { .. }) => {
                return Err(Self::refusal(d, "a PC-relative operand"));
            }
        })
    }

    fn refusal(d: &DispInsn, what: &str) -> Error {
        err!(
            "displaced instruction at {:#x} ({}) has {what}; the relay relocates only jsr (d16,pc), bsr and bra",
            d.addr,
            d.insn
        )
    }
}

#[cfg(test)]
mod tests;
