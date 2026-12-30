//! The static check of the code of a peer voice.

use crate::error::*;

/// Check the static instruction layout and control transfers of the payload and return where
/// instructions start, one flag per word. The calling convention still relies on the voice
/// honoring its ABI.
pub(super) fn check_code(id: &str, bytes: &[u8]) -> Result<Vec<bool>> {
    use coldfire::decode::Form;
    use coldfire::{Ea, Operand};

    let mut starts = vec![false; bytes.len() / 2];
    let mut transfers = Vec::new();
    let mut offset = 0;
    while offset < bytes.len() {
        starts[offset / 2] = true;
        let insn = coldfire::decode_at(bytes, 0, offset)
            .filter(|i| {
                !i.privileged()
                    && i.form != Form::Trap
                    && matches!(i.unit(), "isa_a" | "isa_b" | "isa_c" | "emac")
            })
            .ok_or_else(|| err!("{id}: unsupported peer voice instruction at +{offset:#x}"))?;
        let end = offset + insn.len as usize;
        if end > bytes.len() {
            return Err(err!(
                "{id}: truncated peer voice instruction at +{offset:#x}"
            ));
        }
        let jump_or_call = matches!(insn.form, Form::Jmp | Form::Jsr);
        let operands = insn.operands();
        if jump_or_call && !matches!(operands.first(), Some(Operand::Ea(Ea::PcDisp { .. }))) {
            return Err(err!(
                "{id}: non-local peer voice jump or call at +{offset:#x}"
            ));
        }
        let inside = |target: u32| (target as usize) < bytes.len() && target.is_multiple_of(2);
        for operand in &operands {
            match *operand {
                Operand::Ea(Ea::AbsW(_) | Ea::AbsL(_) | Ea::PcIdx { .. }) => {
                    return Err(err!("{id}: non-local peer voice operand at +{offset:#x}"));
                }
                Operand::Ea(Ea::PcDisp { base, d16 }) => {
                    let target = base.wrapping_add_signed(d16 as i32);
                    if !inside(target) {
                        return Err(err!("{id}: non-local peer voice operand at +{offset:#x}"));
                    }
                    if jump_or_call {
                        transfers.push((offset, target));
                    }
                }
                Operand::Target(target) => transfers.push((offset, target)),
                _ => {}
            }
        }
        if end == bytes.len() && !matches!(insn.form, Form::Rts | Form::Bra | Form::Jmp) {
            return Err(err!("{id}: peer voice falls through the end of its text"));
        }
        offset = end;
    }
    for (offset, target) in transfers {
        if !target.is_multiple_of(2) || !starts.get(target as usize / 2).copied().unwrap_or(false) {
            return Err(err!(
                "{id}: non-local peer voice instruction target at +{offset:#x}"
            ));
        }
    }
    Ok(starts)
}

/// The bytes of stack that a call of the function in `from .. to` of checked voice code can use, its return address included: the sum of every move of the stack
/// pointer downwards in it, so an upper bound. A stack pointer that is set from a register has no bound and is refused.
pub(super) fn stack_bytes(id: &str, bytes: &[u8], from: usize, to: usize) -> Result<u32> {
    use coldfire::decode::Form;
    use coldfire::{Ea, Operand};

    let mut need = 4;
    let mut offset = from;
    while offset < to {
        let insn = coldfire::decode_at(bytes, 0, offset)
            .ok_or_else(|| err!("{id}: unsupported peer voice instruction at +{offset:#x}"))?;
        let operands = insn.operands();
        let to_sp = matches!(operands.last(), Some(Operand::Ea(Ea::An(7))));
        let amount = match operands.first() {
            Some(Operand::Imm(v) | Operand::Ea(Ea::Imm(v))) => Some(*v as i32),
            Some(Operand::Ea(Ea::Disp(7, d))) if insn.form == Form::Lea => Some(i32::from(*d)),
            _ => None,
        };
        let down = match insn.form {
            Form::Pea | Form::Jsr | Form::Bsr => Some(4), // a call pushes its return address
            Form::Link => match operands.get(1) {
                Some(Operand::Imm(v)) => Some(4 + (-(*v as i32)).max(0)),
                _ => None,
            },
            Form::Lea | Form::Adda | Form::Addq if to_sp => amount.map(|v| (-v).max(0)),
            Form::Suba | Form::Subq if to_sp => amount.map(|v| v.max(0)),
            Form::Movea if to_sp => None,
            _ if operands.iter().any(|o| *o == Operand::Ea(Ea::Pre(7))) => Some(4),
            _ => Some(0),
        };
        let down = down.ok_or_else(|| {
            err!("{id}: the stack of the peer voice at +{offset:#x} has no fixed size")
        })?;
        need += down as u32;
        offset += insn.len as usize;
    }
    Ok(need)
}

/// Whether checked voice code holds a local call.
pub(super) fn has_calls(bytes: &[u8]) -> bool {
    use coldfire::decode::Form;
    let mut offset = 0;
    while let Some(insn) = coldfire::decode_at(bytes, 0, offset).filter(|_| offset < bytes.len()) {
        if matches!(insn.form, Form::Jsr | Form::Bsr) {
            return true;
        }
        offset += insn.len as usize;
    }
    false
}
