//! [`DeclaredModule`]: a placed module and its `EXPORTS` items, what a service reads the module's declaration from at a commit.

use crate::{Declaration, LoadedModule, Placed, TableFault, TableKind};
use core::ptr::NonNull;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DeclaredModule<'a> {
    memory: LoadedModule<Placed>,
    exports: &'a [u8],
}

impl<'a> DeclaredModule<'a> {
    /// The `len` bytes at `image` (code, data and bss) of a module placed at the device address `base`, with the `EXPORTS` items of its header table.
    ///
    /// # Safety
    /// The `len` bytes at `image` are readable for as long as the value, or a copy of it, is read.
    pub unsafe fn placed(
        image: NonNull<u8>,
        base: u32,
        len: u32,
        exports: &'a [u8],
    ) -> DeclaredModule<'a> {
        DeclaredModule {
            // SAFETY: the caller's contract is this function's own
            memory: unsafe { LoadedModule::placed(image, base, len) },
            exports,
        }
    }

    pub(crate) fn memory_and_exports(&self) -> (&LoadedModule<Placed>, &'a [u8]) {
        (&self.memory, self.exports)
    }

    /// The four tables of the module, each empty when the module does not export it. Entries are read on demand, and [`crate::check`] judges them.
    pub fn declaration(
        &self,
    ) -> Result<Declaration<'_, LoadedModule<Placed>>, (TableKind, TableFault<()>)> {
        let table = |kind| self.declared_table(kind).map_err(|fault| (kind, fault));
        Ok(Declaration::new(
            &self.memory,
            table(TableKind::Machines)?,
            table(TableKind::Effects)?,
            table(TableKind::Parameters)?,
            table(TableKind::Pages)?,
        ))
    }
}
