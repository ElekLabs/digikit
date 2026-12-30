//! One parameter: its fields, the machine or effect its `unit` names and the earlier parameter its `above` names.

use super::{put, ModuleDeclaration};
use crate::{LoadedModule, Memory as _, ParameterDef, TableKind};
use crate::{Reason, Relocations};
use dkheader::name_hash_bytes;
use dkrt_abi::declared::{unit_kind, DeclaredParameter, NONE};

impl<R: Relocations> ModuleDeclaration<R> {
    pub(super) fn parameter(&self, i: u32, out: &mut DeclaredParameter) -> Result<(), Reason> {
        let p = self.parameter_def(i)?;
        let unit = p.unit();
        (out.unit_kind, out.unit) = match unit {
            None => (unit_kind::SETTING, NONE),
            Some(unit) => match self.named(TableKind::Machines, unit)? {
                Some(machine) => (unit_kind::MACHINE, machine),
                None => (
                    unit_kind::EFFECT,
                    self.named(TableKind::Effects, unit)?
                        .ok_or(Reason::BadReference)?,
                ),
            },
        };
        out.above = match p.above() {
            None => NONE,
            Some(lower) => self.earlier(i, unit, lower)?,
        };
        out.glyph = match p.glyph() {
            Some(at) if at & 1 != 0 || !self.memory.contains(at, 1) => {
                return Err(Reason::BadPointer)
            }
            glyph => glyph.unwrap_or(0),
        };
        out.id = name_hash_bytes(p.id());
        (out.min, out.max, out.def) = (p.min(), p.max(), p.def());
        (out.feel, out.role, out.display) = (p.feel(), p.role(), p.display());
        (out.flags, out.scope) = (p.flags(), p.scope());
        // a knob of a machine has no DSP range: its words carry the options of a list and the list it depends on
        out.dsp = match out.unit_kind {
            unit_kind::MACHINE => {
                let [offered, retired] = p.options();
                let depends = match p.depends() {
                    None => NONE,
                    Some(list) => self.earlier(i, unit, list)?,
                };
                [offered, retired, depends]
            }
            _ => p.dsp(),
        };
        out.min_gap = p.min_gap();
        out.on_click = p.on_click().unwrap_or(0);
        out.arg = p.arg().unwrap_or(0);
        put(&mut out.label, p.label())?;
        put(&mut out.short_label, p.short_label())
    }

    pub(super) fn parameter_def(
        &self,
        i: u32,
    ) -> Result<ParameterDef<'_, LoadedModule<R>>, Reason> {
        self.row(TableKind::Parameters, i).map(ParameterDef)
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
