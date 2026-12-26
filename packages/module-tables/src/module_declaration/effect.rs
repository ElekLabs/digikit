//! One effect.

use super::{put, ModuleDeclaration};
use crate::{Reason, Relocations};
use dkheader::name_hash_bytes;
use dkrt_abi::declared::DeclaredEffect;

impl<R: Relocations> ModuleDeclaration<R> {
    /// Effect `i` of the table, decoded into `out`.
    pub fn effect(&self, i: u32, out: &mut DeclaredEffect) -> Result<(), Reason> {
        let effect = self
            .declaration()
            .effect(i)
            .map_err(|_| Reason::Unreadable)?;
        let identity = effect.identity();
        out.id = name_hash_bytes(identity.id());
        out.routes = effect.routes();
        out.route_def = effect.route_def();
        out.mix_def = effect.mix_def();
        out.flags = effect.flags();
        put(&mut out.label, identity.label())?;
        put(&mut out.short_label, identity.short_label())
    }
}
