//! `ModuleBindings::staged_totals`: the totals of a module file that is not placed yet, read from its image as the file holds it, for a reload's check before the old module goes.
//! It reads the counts, the entries' kinds and the targets; a pointer in an unplaced image is an offset from its start, so the image is read at base 0. No callback is looked at
//! (one at offset 0 reads as none here), so this accepts no table: `parse` does, on the placed image.

use super::parse::{ACTION_TABLE, BINDING_TABLE};
use super::ModuleBindings;
use crate::package::bindings::module_tables::{ModuleMemory, TableAt};
use crate::package::bindings::totals::Totals;
use core::ptr::NonNull;
use dkrt_abi::binding::ModuleId;

impl ModuleBindings {
    /// The totals of the tables in the `len` bytes of unrelocated image at `image`, with the `EXPORTS` items of the file's header table in `exports`. A table that cannot be
    /// read counts as none: the load refuses it with its reason.
    ///
    /// # Safety
    /// The `len` bytes at `image` are readable.
    pub(crate) unsafe fn staged_totals(image: NonNull<u8>, len: u32, exports: &[u8]) -> Totals {
        let mut view = ModuleBindings {
            module: ModuleId(0),
            memory: ModuleMemory::of(image, 0, len),
            actions: TableAt::NONE,
            bindings: TableAt::NONE,
        };
        view.actions = ACTION_TABLE
            .find(&view.memory, exports)
            .unwrap_or(TableAt::NONE);
        view.bindings = BINDING_TABLE
            .find(&view.memory, exports)
            .unwrap_or(TableAt::NONE);
        view.totals()
    }
}
