//! The machines and the effects: the identity both start with, and the unit a `unit` text names.

use super::{put, ModuleDeclaration};
use crate::{EffectDef, Identity, Reason, Relocations, TableKind};
use dkheader::name_hash_bytes;
use dkrt_abi::declared::{DeclaredEffect, DeclaredMachine};

impl<R: Relocations> ModuleDeclaration<R> {
    pub(super) fn machine(&self, i: u32, out: &mut DeclaredMachine) -> Result<(), Reason> {
        let identity = Identity(self.row(TableKind::Machines, i)?);
        out.id = name_hash_bytes(identity.id());
        put(&mut out.label, identity.label())?;
        put(&mut out.short_label, identity.short_label())
    }

    pub(super) fn effect(&self, i: u32, out: &mut DeclaredEffect) -> Result<(), Reason> {
        let effect = EffectDef(Identity(self.row(TableKind::Effects, i)?));
        let identity = effect.identity();
        out.id = name_hash_bytes(identity.id());
        out.routes = effect.routes();
        out.route_def = effect.route_def();
        out.mix_def = effect.mix_def();
        out.flags = effect.flags();
        put(&mut out.label, identity.label())?;
        put(&mut out.short_label, identity.short_label())
    }

    /// The place of the unit with `id` in the machine or the effect table.
    pub(super) fn named(&self, table: TableKind, id: &[u8]) -> Result<Option<u32>, Reason> {
        for i in 0..self.count(table) {
            if Identity(self.row(table, i)?).id() == id {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }
}
