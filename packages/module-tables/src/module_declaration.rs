//! [`ModuleDeclaration`]: a checked view of the four declaration tables of one module as a service is given them (`dkrt_abi::declared`), in the module's own image (the layouts of `[limits.module_declaration]`, `dkrt_sdk::declaration`).
//! It keeps where each table is and nothing else: every entry is read on demand, through the same decode that judged it. The one way to make one is
//! [`ModuleDeclaration::read`], which decodes every entry once, so a value that exists had every text, address and reference checked; a module that wrote to its image since then
//! gives no entry, never a wild address. The view reads the image, so it lives no longer than the image.
//!
//! - `tables`: where the four tables are, found by their exports.
//! - `machine`, `effect`, `parameter`, `page`: the decode of one entry into the `Declared*` of `dkrt_abi::declared`.
//!
//! What is checked here protects the device from a damaged or hand-made file: every address lies inside the module, counts have their limits, texts fit their fields, a
//! reference names an entry, every loop is bounded by a count. What only makes a wrong row (the characters of an id, an id given twice, a label that is empty, a range, a field
//! of another kind) is the packer's (`module_tables::check`) and is not read again.

mod effect;
mod machine;
mod page;
mod parameter;
mod tables;

use crate::{Declaration, LoadedModule, Reason, Refusal, Relocations, TableKind};
use dkrt_abi::declared::{
    DeclaredCounts, DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ModuleDeclaration<R: Relocations> {
    memory: LoadedModule<R>,
    /// Machines, effects, parameters, pages.
    tables: [crate::Table; 4],
}

impl<R: Relocations> ModuleDeclaration<R> {
    /// The view of the tables of the module read through `memory`, with the `EXPORTS` items of its header table; `None` for a module with no table or tables of no entries.
    pub fn read(memory: LoadedModule<R>, exports: &[u8]) -> Result<Option<Self>, Refusal> {
        let tables = tables::find(&memory, exports)?;
        if tables.iter().all(|t| t.count() == 0) {
            return Ok(None);
        }
        let view = ModuleDeclaration { memory, tables };
        view.judge()?;
        Ok(Some(view))
    }

    /// Decode every entry once, in table order: the first that does not decode is the refusal.
    fn judge(&self) -> Result<(), Refusal> {
        let counts = self.counts();
        let refused = |table, i: u32| move |reason| Refusal::of(table, Some(i), reason);
        let mut machine = DeclaredMachine::EMPTY;
        for i in 0..u32::from(counts.machines) {
            self.machine(i, &mut machine)
                .map_err(refused(TableKind::Machines, i))?;
        }
        let mut effect = DeclaredEffect::EMPTY;
        for i in 0..u32::from(counts.effects) {
            self.effect(i, &mut effect)
                .map_err(refused(TableKind::Effects, i))?;
        }
        let mut parameter = DeclaredParameter::EMPTY;
        for i in 0..u32::from(counts.parameters) {
            self.parameter(i, &mut parameter)
                .map_err(refused(TableKind::Parameters, i))?;
        }
        let mut page = DeclaredPage::EMPTY;
        for i in 0..u32::from(counts.pages) {
            self.page(i, &mut page)
                .map_err(refused(TableKind::Pages, i))?;
        }
        Ok(())
    }

    /// The counts are at most `[limits.max]`, so they fit.
    pub fn counts(&self) -> DeclaredCounts {
        let [machines, effects, parameters, pages] = self.tables.map(|t| t.count() as u16);
        DeclaredCounts {
            machines,
            effects,
            parameters,
            pages,
        }
    }

    /// The reader of `module-tables` over these tables.
    fn declaration(&self) -> Declaration<'_, LoadedModule<R>> {
        let [machines, effects, parameters, pages] = self.tables;
        Declaration::new(&self.memory, machines, effects, parameters, pages)
    }

    fn count(&self, kind: TableKind) -> u32 {
        self.declaration().count(kind)
    }
}

/// `text` NUL padded into `field`, which keeps room for the NUL.
fn put(field: &mut [u8], text: &[u8]) -> Result<(), Reason> {
    if text.len() >= field.len() {
        return Err(Reason::TextTooLong);
    }
    for (i, to) in field.iter_mut().enumerate() {
        *to = text.get(i).copied().unwrap_or(0);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
