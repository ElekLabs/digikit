//! One machine.

use super::{put, ModuleDeclaration};
use crate::{Reason, Relocations};
use dkheader::name_hash_bytes;
use dkrt_abi::declared::DeclaredMachine;

impl<R: Relocations> ModuleDeclaration<R> {
    /// Machine `i` of the table, decoded into `out`.
    pub fn machine(&self, i: u32, out: &mut DeclaredMachine) -> Result<(), Reason> {
        let machine = self
            .declaration()
            .machine(i)
            .map_err(|_| Reason::Unreadable)?;
        let identity = machine.identity();
        out.id = name_hash_bytes(identity.id());
        put(&mut out.label, identity.label())?;
        put(&mut out.short_label, identity.short_label())
    }
}
