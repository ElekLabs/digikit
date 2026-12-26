//! One parameter: its fields, the machine or effect its `unit` names and the earlier parameter its `above` names.

use super::{put, ModuleDeclaration};
use crate::{Memory as _, ParameterDef, TableKind};
use crate::{Reason, Relocations};
use dkheader::name_hash_bytes;
use dkrt_abi::declared::{unit_kind, DeclaredParameter, NONE};

impl<R: Relocations> ModuleDeclaration<R> {
    /// Parameter `i` of the table, decoded into `out`, its references resolved.
    pub fn parameter(&self, i: u32, out: &mut DeclaredParameter) -> Result<(), Reason> {
        let p = self.parameter_def(i)?;
        (out.unit_kind, out.unit) = match p.unit() {
            None => (unit_kind::SETTING, NONE),
            Some(unit) => match self.machine_named(unit)? {
                Some(machine) => (unit_kind::MACHINE, machine),
                None => (unit_kind::EFFECT, self.effect_named(unit)?),
            },
        };
        out.above = match p.above() {
            None => NONE,
            Some(lower) => self.earlier(i, p.unit(), lower)?,
        };
        out.glyph = match p.glyph() {
            Some(at) if at & 1 != 0 || !self.in_image(at) => return Err(Reason::BadPointer),
            glyph => glyph.unwrap_or(0),
        };
        out.id = name_hash_bytes(p.id());
        (out.min, out.max, out.def) = (p.min(), p.max(), p.def());
        (out.feel, out.role, out.display) = (p.feel(), p.role(), p.display());
        (out.flags, out.scope) = (p.flags(), p.scope());
        out.dsp = p.dsp();
        out.min_gap = p.min_gap();
        out.on_click = p.on_click().unwrap_or(0);
        out.arg = p.arg().unwrap_or(0);
        put(&mut out.label, p.label())?;
        put(&mut out.short_label, p.short_label())
    }

    pub(super) fn parameter_def(&self, i: u32) -> Result<ParameterDef<'_>, Reason> {
        self.declaration()
            .parameter(i)
            .map_err(|_| Reason::Unreadable)
    }

    fn in_image(&self, at: u32) -> bool {
        self.memory.contains(at, 1)
    }

    /// The place of the machine with `id`.
    pub(super) fn machine_named(&self, id: &[u8]) -> Result<Option<u32>, Reason> {
        for i in 0..self.count(TableKind::Machines) {
            let machine = self
                .declaration()
                .machine(i)
                .map_err(|_| Reason::Unreadable)?;
            if machine.identity().id() == id {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }

    /// The place of the effect with `id`.
    fn effect_named(&self, id: &[u8]) -> Result<u32, Reason> {
        for i in 0..self.count(TableKind::Effects) {
            let effect = self
                .declaration()
                .effect(i)
                .map_err(|_| Reason::Unreadable)?;
            if effect.identity().id() == id {
                return Ok(i);
            }
        }
        Err(Reason::BadReference)
    }

    /// The place of the parameter before `i` of the same `unit` with the id `id`.
    fn earlier(&self, i: u32, unit: Option<&[u8]>, id: &[u8]) -> Result<u32, Reason> {
        for j in 0..i {
            let other = self.parameter_def(j)?;
            if other.unit() == unit && other.id() == id {
                return Ok(j);
            }
        }
        Err(Reason::BadReference)
    }
}
