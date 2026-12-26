//! [`MenuRowRegistry`]: the menu rows of the loaded files, in load order. A row is held from the load's check, published when the file goes live and withdrawn when it goes,
//! each safe to repeat. A row's key is the hash of its file's path and the number of its publish: each publish has a new one, so a file loaded again, into any record, has a
//! new key, and a key that no longer matches opens nothing.

use super::{MenuRow, TextAt};
use crate::package::bindings::{Reason, Refusal, Table};
use core::cell::RefCell;
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_menu_list::MenuRowKey;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::{E_NOT_FOUND, REC_CEIL};

/// The most rows: one for each module record.
const ROWS: usize = REC_CEIL;

#[derive(Clone, Copy)]
struct Held {
    owner: ModuleOwner,
    /// The load generation of the owner's record, which the core checks before it runs the file.
    generation: u16,
    /// The registry's revision at the publish, which no other publish has; `None` until then.
    published: Option<u32>,
    path: u32,
    row: MenuRow,
}

impl Held {
    fn key(&self) -> Option<MenuRowKey> {
        Some(MenuRowKey::new(self.path, self.published?))
    }
}

pub(crate) struct MenuRowRegistry {
    /// The first `len` are held; the live ones are in the order they were published.
    rows: [Option<Held>; ROWS],
    len: usize,
    revision: u32,
}

impl MenuRowRegistry {
    pub(crate) const fn new() -> MenuRowRegistry {
        MenuRowRegistry {
            rows: [None; ROWS],
            len: 0,
            revision: 0,
        }
    }

    /// Moves when a row is published or withdrawn.
    pub(crate) fn revision(&self) -> u32 {
        self.revision
    }

    fn held(&self) -> impl Iterator<Item = &Held> {
        self.rows[..self.len].iter().flatten()
    }

    fn live(&self) -> impl Iterator<Item = &Held> {
        self.held().filter(|h| h.published.is_some())
    }

    /// Keep the row of the file in `owner`'s record, whose store path hashes to `path`, until it goes live. Replaces what the record held.
    pub(crate) fn hold<C: CoreApi>(
        &mut self,
        core: &C,
        owner: ModuleOwner,
        path: u32,
        row: MenuRow,
    ) -> Result<(), Refusal> {
        self.withdraw(owner);
        let Some(slot) = self.rows.get_mut(self.len) else {
            return Err(Refusal::of(Table::MenuRow, None, Reason::Full));
        };
        *slot = Some(Held {
            owner,
            generation: core.load_generation(owner.id()),
            published: None,
            path,
            row,
        });
        self.len += 1;
        Ok(())
    }

    /// The place of the row of `owner` among the held.
    fn place(&self, owner: ModuleOwner) -> Option<usize> {
        self.held().position(|h| h.owner == owner)
    }

    /// Take the row at `i` out; the ones after it move up.
    fn take(&mut self, i: usize) -> Option<Held> {
        let held = self.rows.get_mut(i)?.take()?;
        self.rows[i..self.len].rotate_left(1);
        self.len -= 1;
        Some(held)
    }

    /// The file in `owner`'s record is live: its row is the newest. Nothing is done for a record with no row or a live one.
    pub(crate) fn publish(&mut self, owner: ModuleOwner) {
        let Some(mut held) = self
            .place(owner)
            .filter(|&i| self.rows[i].is_some_and(|h| h.published.is_none()))
            .and_then(|i| self.take(i))
        else {
            return;
        };
        self.revision = self.revision.wrapping_add(1);
        held.published = Some(self.revision);
        self.rows[self.len] = Some(held);
        self.len += 1;
    }

    /// The file in `owner`'s record is gone, or its load failed: its row is dropped.
    pub(crate) fn withdraw(&mut self, owner: ModuleOwner) {
        if let Some(held) = self.place(owner).and_then(|i| self.take(i)) {
            if held.published.is_some() {
                self.revision = self.revision.wrapping_add(1);
            }
        }
    }

    /// The live rows.
    pub(crate) fn count(&self) -> usize {
        self.live().count()
    }

    /// The key and the text of the `i`th live row, in load order.
    pub(crate) fn row(&self, i: usize) -> Option<(MenuRowKey, TextAt)> {
        let h = self.live().nth(i)?;
        Some((h.key()?, h.row.text))
    }

    /// Run the `open` of the live row `key` names as its module: `OK`, or `E_NOT_FOUND` when no row has the key (nothing ran). The registry is let go before the module
    /// runs. UI task only.
    pub(crate) fn open<C: CoreApi>(
        registry: &RefCell<MenuRowRegistry>,
        core: &C,
        key: MenuRowKey,
    ) -> i32 {
        // its own statement: the borrow ends here
        let held = registry
            .borrow()
            .live()
            .find(|h| h.key() == Some(key))
            .copied();
        let Some(held) = held else {
            return E_NOT_FOUND;
        };
        // SAFETY: `open` is callable in the image of the file (`ModuleMemory::callable`), which `parse` checked. It is a `void (*)(void *)`: the index a `ModuleFn` also takes is ignored
        // by the callee under the ColdFire's C calling convention.
        let f: ModuleFn = unsafe { dkrt_abi::dev_fn!(held.row.open) };
        // SAFETY: the core runs `f` only while its owner is loaded at this generation; `arg` is what the module gave.
        unsafe {
            core.call_module(
                held.owner.id(),
                held.generation,
                f,
                held.row.arg as usize as *mut u8,
                0,
            )
        }
    }
}

#[cfg(test)]
mod tests;
