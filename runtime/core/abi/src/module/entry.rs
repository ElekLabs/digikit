//! `ModuleEntry`: everything the resident core keeps about one module of the selection, in the module's own record (`ModuleRecord` starts with it). The resident reaches it through
//! `DKRT_INDEX` and checks the address and the magic before it reads (`ModuleEntry::fits`, `is_live`); the system package owns the memory. An entry with no image behind it (an
//! unloaded or failed module) is a small record of its own: `used` is 0 and the row says what became of the module.
use super::Module;
use crate::state::{BootRow, NAME_LEN};
use dkrt_sdk::NEEDS_LEN;

/// "MREC": the first word of a live entry; cleared when the record is released.
pub const ENTRY_MAGIC: u32 = 0x4d52_4543;

/// One module's entry. `repr(C)`: the fields are in this order and the ColdFire size is the sum of their sizes (`ENTRY_BYTES`); host tools read it by offset.
#[repr(C)]
#[derive(Clone)]
pub struct ModuleEntry {
    magic: u32,
    module: Module,
    /// The store path the module was loaded from (NUL padded).
    path: [u8; 64],
    /// The boot report row: state, load status, detail, missing module, file name, path hash.
    row: BootRow,
    /// The address of the module's `menu` (0: none).
    menu: u32,
    /// The runtime version the module needs (`MODULES` reports it).
    runtime: u32,
    /// The menu objects built for the module (`dkrt_menu_built`): a menu keeps pointers into the module's code and data, so a module with one is not unloaded or reloaded.
    menu_objs: u8,
    pad: [u8; 3],
}

/// The bytes of a `ModuleEntry` on the ColdFire.
pub const ENTRY_BYTES: usize = 4 + 52 + 64 + 60 + 4 + 4 + 4;

// The ColdFire size is the sum of the fields (no hidden padding) and the number the host fit counts with; the host's types are the same width, there are no pointers in the entry.
const _: () = {
    assert!(core::mem::size_of::<ModuleEntry>() == ENTRY_BYTES);
    assert!(core::mem::size_of::<BootRow>() == 60);
    assert!(NAME_LEN == 28 && NEEDS_LEN == 12);
};

impl ModuleEntry {
    /// An entry of a module that is selected and has done nothing: a live magic, no module, the row SELECTED.
    pub const fn new() -> ModuleEntry {
        ModuleEntry {
            magic: ENTRY_MAGIC,
            module: Module {
                used: 0,
                name: [0; 32],
                version: 0,
                base: 0,
                size: 0,
                fini: 0,
            },
            path: [0; 64],
            row: BootRow::SELECTED,
            menu: 0,
            runtime: 0,
            menu_objs: 0,
            pad: [0; 3],
        }
    }

    /// An entry whose module is not loaded and has done what `row` says (a module selected at the boot that did not load).
    pub fn of_row(row: &BootRow) -> ModuleEntry {
        let mut e = ModuleEntry::new();
        e.row = *row;
        e
    }

    /// The entry of this module once its block is gone: not in use, no image, no menu; the name, the path and the row stay (an unload makes an ACTIVE row UNLOADED), so that
    /// a reload finds its name and a host finds its story.
    pub fn demoted(&self) -> ModuleEntry {
        let mut e = ModuleEntry::of_row(&self.row);
        e.row.unloaded();
        e.module.name = self.module.name;
        e.path = self.path;
        e.runtime = self.runtime;
        e
    }

    /// May an entry be at device address `at`, in the arena `[lo, hi)`: aligned for the target and whole inside it (the ColdFire aligns a word to 2 bytes)? The resident asks before it reads through a slot of `DKRT_INDEX`.
    pub const fn fits(at: u32, lo: u32, hi: u32) -> bool {
        let size = ENTRY_BYTES as u32;
        at % (core::mem::align_of::<ModuleEntry>() as u32) == 0
            && hi >= lo
            && hi - lo >= size
            && at >= lo
            && at - lo <= hi - lo - size
    }

    /// Does the entry hold its magic (it has not been released or overwritten)?
    pub fn is_live(&self) -> bool {
        self.magic == ENTRY_MAGIC
    }

    /// Cleared at release: a stale pointer to the entry fails `is_live`.
    pub fn clear_magic(&mut self) {
        self.magic = 0;
    }

    pub fn module(&self) -> &Module {
        &self.module
    }

    pub fn module_mut(&mut self) -> &mut Module {
        &mut self.module
    }

    /// The store path the module was loaded from.
    pub fn path(&self) -> &[u8; 64] {
        &self.path
    }

    pub fn path_mut(&mut self) -> &mut [u8; 64] {
        &mut self.path
    }

    pub fn row(&self) -> &BootRow {
        &self.row
    }

    pub fn row_mut(&mut self) -> &mut BootRow {
        &mut self.row
    }

    /// The boot loop's row for this module, which it settled once the record existed.
    pub fn set_row(&mut self, row: &BootRow) {
        self.row = *row;
    }

    /// The address of the module's `menu` (0: none).
    pub fn menu(&self) -> u32 {
        self.menu
    }

    /// The module's `menu` address; the menu objects built for it start at 0 with the module in it.
    pub fn set_menu(&mut self, addr: u32) {
        self.menu = addr;
        self.menu_objs = 0;
    }

    /// Menu objects built for the module and not released yet.
    pub fn menu_objs(&self) -> u8 {
        self.menu_objs
    }

    /// `dkrt_menu_built`: one more hold on the module.
    pub fn hold_menu(&mut self) {
        self.menu_objs = self.menu_objs.saturating_add(1);
    }

    /// `dkrt_menu_release`: one hold less; the count stops at 0.
    pub fn release_menu(&mut self) {
        self.menu_objs = self.menu_objs.saturating_sub(1);
    }

    /// The runtime version the module needs.
    pub fn runtime(&self) -> u32 {
        self.runtime
    }

    pub fn set_runtime(&mut self, v: u32) {
        self.runtime = v;
    }
}

impl Default for ModuleEntry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
