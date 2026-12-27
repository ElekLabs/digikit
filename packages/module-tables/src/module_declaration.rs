//! [`ModuleDeclaration`]: a checked view of the four declaration tables of one module as a service is given them (`dkrt_abi::declared`), in the module's own image (the layouts of `[limits.module_declaration]`, `dkrt_sdk::declaration`).
//! It keeps where each table is and nothing else: every entry is read on demand, through the same decode that judged it. The one way to make one is
//! [`ModuleDeclaration::read`], which decodes every entry once, so a value that exists had every text, address and reference checked; a module that wrote to its image since then
//! gives no entry, never a wild address. The view reads the image, so it lives no longer than the image.
//!
//! - `tables`: where the four tables are, found by their exports.
//! - `wanted`: [`Wanted`], which entry is asked for and where it goes. `parts`: [`Parts`], what a holder of many views keeps of one.
//! - `unit` (machines and effects), `parameter`, `page`: the decode of one entry into the `Declared*` of `dkrt_abi::declared`.
//!
//! What is checked here protects the device from a damaged or hand-made file: every address lies inside the module, counts have their limits, texts fit their fields, a
//! reference names an entry, every loop is bounded by a count. What only makes a wrong row (the characters of an id, an id given twice, a label that is empty, a range, a field
//! of another kind) is the packer's (`module_tables::check`) and is not read again.

mod page;
mod parameter;
mod parts;
mod tables;
mod unit;
mod wanted;

pub use parts::Parts;
pub use wanted::Wanted;

use crate::declaration::fields;
use crate::row::Row;
use crate::{LoadedModule, Reason, Refusal, Relocations, TableKind};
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

    /// Entry `i` of the table that `out` is of, decoded into it, its references resolved. `BadReference` past the count.
    pub fn entry(&self, i: u32, out: Wanted<'_>) -> Result<(), Reason> {
        if i >= self.count(out.table()) {
            return Err(Reason::BadReference);
        }
        match out {
            Wanted::Machine(out) => self.machine(i, out),
            Wanted::Effect(out) => self.effect(i, out),
            Wanted::Parameter(out) => self.parameter(i, out),
            Wanted::Page(out) => self.page(i, out),
        }
    }

    /// Decode every entry once, in table order: the first that does not decode is the refusal.
    fn judge(&self) -> Result<(), Refusal> {
        // SAFETY: all four are integers and arrays of them, so all zero is a value. Each is only written: zero is shorter code than their `EMPTY`.
        let (mut machine, mut effect, mut parameter, mut page): (
            DeclaredMachine,
            DeclaredEffect,
            DeclaredParameter,
            DeclaredPage,
        ) = unsafe { core::mem::zeroed() };
        for table in [
            TableKind::Machines,
            TableKind::Effects,
            TableKind::Parameters,
            TableKind::Pages,
        ] {
            for i in 0..self.count(table) {
                let out = match table {
                    TableKind::Machines => Wanted::Machine(&mut machine),
                    TableKind::Effects => Wanted::Effect(&mut effect),
                    TableKind::Parameters => Wanted::Parameter(&mut parameter),
                    TableKind::Pages => Wanted::Page(&mut page),
                };
                self.entry(i, out)
                    .map_err(|reason| Refusal::of(table, Some(i), reason))?;
            }
        }
        Ok(())
    }

    /// What the view is made of, for a holder of many to keep: the image, its device address, its bytes and the tables. Only for a placed image (`from_parts`).
    pub fn parts(&self) -> Parts {
        Parts {
            image: self.memory.image(),
            base: self.memory.base(),
            len: self.memory.len(),
            tables: self.tables,
        }
    }

    /// The view `parts` was taken from, of a placed image; nothing is judged again.
    ///
    /// # Safety
    /// `parts` came from a view that was read, and the image is still readable for as long as the value is used.
    pub unsafe fn from_parts(parts: Parts) -> ModuleDeclaration<R> {
        ModuleDeclaration {
            // SAFETY: the caller's contract is this function's own
            memory: unsafe { LoadedModule::placed(parts.image, parts.base, parts.len) },
            tables: parts.tables,
        }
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

    /// Entry `i` (under the count) of the table of `kind`: the one read of this view.
    #[inline(never)]
    fn row(&self, kind: TableKind, i: u32) -> Result<Row<'_, LoadedModule<R>>, Reason> {
        let entry = self.tables[kind as usize].entry(i);
        Row::read(&self.memory, &entry, fields(kind)).map_err(|_| Reason::Unreadable)
    }

    fn count(&self, kind: TableKind) -> u32 {
        self.tables[kind as usize].count()
    }
}

/// `text` NUL padded into `field`, which keeps room for the NUL.
#[inline(never)]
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
