//! The interrupt handler of card code: what `[[interrupt]]` of a module.toml declares, who may declare it, and the one rule on `rte`.
//!
//! `rte` is privileged and returns from an exception frame: anywhere but at the end of a handler that the processor entered through a vector it
//! takes the processor to a wild address. So card code holds `rte` only as the last instruction of the one declared handler of a module that
//! `ports/fw/interrupt.toml` names. The same rules run when the object is built and when the file is packed, so an object that is older than its
//! module.toml is refused too.

use crate::error::*;
use coldfire::{Form, Operand};
use patchkit_firmware::interrupt_source::{self, InterruptSource};
use serde::Deserialize;

/// `[[interrupt]]`: the source (a name of `ports/fw/interrupt.toml`) and the handler, a global function of the object with a size.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterruptDef {
    pub source: String,
    pub handler: String,
}

/// The interrupt handler that a module may have.
#[derive(Clone, Copy, Debug)]
pub struct Interrupt<'a> {
    module: &'a str,
    pub handler: &'a str,
    pub source: &'static InterruptSource,
}

impl<'a> Interrupt<'a> {
    /// The `[[interrupt]]` of module `module`, when it may have it: one a module, a declared source, and the module a user of the source.
    pub fn of(module: &'a str, defs: &'a [InterruptDef]) -> Result<Option<Self>> {
        let def = match defs {
            [] => return Ok(None),
            [def] => def,
            _ => return Err(err!("{module}: one [[interrupt]] for a module")),
        };
        let Some(source) = interrupt_source::all()
            .iter()
            .find(|s| s.name == def.source)
        else {
            return Err(err!("{module}: no interrupt source {}", def.source));
        };
        if !source.users.iter().any(|u| u == module) {
            return Err(err!("{module}: may not take {}", def.source));
        }
        Ok(Some(Self {
            module,
            handler: &def.handler,
            source,
        }))
    }

    /// The handler may be in an object only for devices that have the source. No devices is every device.
    pub fn require_devices(&self, devices: &[String]) -> Result<()> {
        let have = &self.source.devices;
        let not = devices.iter().find(|d| !have.contains(d));
        match not {
            None if !devices.is_empty() => Ok(()),
            _ => Err(err!(
                "{}: {} is for {} only, not {}",
                self.module,
                self.source.name,
                have.join(" and "),
                not.map_or("every device", String::as_str)
            )),
        }
    }
}

/// What an `rte` outside the handler is told.
pub const STRAY_RTE: &str = "`rte` is only the end of the declared interrupt handler";

/// The declared handler where the object was linked: its start address and size.
#[derive(Clone, Copy, Debug)]
pub struct Handler<'a> {
    pub name: &'a str,
    pub start: u32,
    pub size: u32,
}

/// The address of the `rte` that the handler ends with, in `image` loaded at `base`. A handler that has no size, has not exactly one `rte` as
/// its last instruction, or can leave another way (`rts`, `jmp`, a branch out of it) is refused.
pub fn handler_return(image: &[u8], base: u32, h: &Handler) -> Result<u32> {
    let name = h.name;
    if h.size == 0 {
        return Err(err!("interrupt handler {name}: no .size"));
    }
    let end = h.start.wrapping_add(h.size);
    let (mut at, mut rtes, mut last) = (h.start, 0, None);
    while at < end {
        let insn = coldfire::decode_at(image, base, at.wrapping_sub(base) as usize)
            .ok_or_else(|| err!("interrupt handler {name}: illegal encoding"))?;
        let leaves = match insn.form {
            Form::Rts | Form::Jmp => true,
            // a branch out of the handler; a call (`bsr`, `jsr`) comes back
            _ => {
                insn.flow() != "call"
                    && insn
                        .operands()
                        .iter()
                        .any(|o| matches!(*o, Operand::Target(t) if t < h.start || t >= end))
            }
        };
        if leaves {
            return Err(err!(
                "interrupt handler {name}: leaves by `{}` at +{:#x}",
                insn.mnemonic(),
                at - h.start
            ));
        }
        rtes += u32::from(insn.form == Form::Rte);
        last = Some((at, insn.form));
        at += u32::from(insn.len).max(2);
    }
    match last {
        Some((at, Form::Rte)) if rtes == 1 && at + 2 == end => Ok(at),
        _ => Err(err!(
            "interrupt handler {name}: needs one `rte`, as its last instruction (has {rtes})"
        )),
    }
}

/// Refuse an `rte` in the code `ranges` of `image` that is not the end of the declared handler.
pub fn refuse_stray_rte(
    image: &[u8],
    base: u32,
    ranges: &[(u32, u32)],
    handler: Option<&Handler>,
) -> Result<()> {
    let allowed = handler
        .map(|h| handler_return(image, base, h))
        .transpose()?;
    for &(lo, hi) in ranges {
        let mut at = lo;
        while at < hi {
            let insn = coldfire::decode_at(image, base, at.wrapping_sub(base) as usize);
            if insn.is_some_and(|i| i.form == Form::Rte) && allowed != Some(at) {
                return Err(err!("{:#x}: {STRAY_RTE}", at - base));
            }
            at += insn.map_or(2, |i| u32::from(i.len).max(2));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
