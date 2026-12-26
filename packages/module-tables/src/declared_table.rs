//! [`DeclaredModule::declared_table`]: where the table of one kind is in a module, found by its exports: the names, the most entries a module may have and the least an entry is.

use crate::{DeclaredModule, Table, TableFault, TableKind};
use dkheader::name_hash;
use dkrt_sdk::declaration as layout;
use dkrt_sdk::limits;

impl DeclaredModule<'_> {
    /// The table of `kind`; [`Table::NONE`] when the module does not export it. A table without its count export does not read ([`TableFault::NotWhole`]).
    pub fn declared_table(&self, kind: TableKind) -> Result<Table, TableFault<()>> {
        let (first, count, most, least) = match kind {
            TableKind::Machines => (
                const { name_hash("dk_module_machines") },
                const { name_hash("dk_module_machines_count") },
                limits::MACHINE_ROWS,
                layout::MACHINE_DEF_BYTES,
            ),
            TableKind::Effects => (
                const { name_hash("dk_module_effects") },
                const { name_hash("dk_module_effects_count") },
                dkheader::MAX_FX as usize,
                layout::EFFECT_DEF_BYTES,
            ),
            TableKind::Parameters => (
                const { name_hash("dk_module_parameters") },
                const { name_hash("dk_module_parameters_count") },
                limits::PARAM_ROWS,
                layout::PARAMETER_DEF_BYTES,
            ),
            TableKind::Pages => (
                const { name_hash("dk_module_pages") },
                const { name_hash("dk_module_pages_count") },
                limits::MACHINE_PAGES,
                layout::PAGE_DEF_BYTES,
            ),
        };
        let (memory, exports) = self.memory_and_exports();
        let Some(first) = memory.export(exports, first) else {
            return Ok(Table::NONE);
        };
        let count = memory.export(exports, count).ok_or(TableFault::NotWhole)?;
        let stride = |stride, _| {
            if stride < least {
                Err(())
            } else {
                Ok(())
            }
        };
        Table::read(memory, first, count, most as u32, stride)
    }
}

#[cfg(test)]
mod tests;
