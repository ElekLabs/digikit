//! `ModuleBindings::parse`: the one rule that accepts a module's `dk_module_actions` and `dk_module_bindings` (with their `_count` words) in its loaded image, by the layout the SDK declares
//! (`[limits.module_shortcuts]`, `dkrt_sdk::shortcuts`; patchkit's pack-time reader checks the same table with the same numbers). Tables are found through the module's `EXPORTS` items.
//! Every entry is read once by the readers of `entries` that the accessors use; only the place of each table is kept, and no module code runs.
//!
//! The refusals are the packer's, read again on the loaded bytes (a file packed by an older patchkit, or damaged since): a table without its count or not whole in the image, a count
//! over the limit, a stride under the least, a string or callback outside the image, a kind that is not a trigger, a reserved field that is set, an action id given twice or a trigger
//! with no `on`, a binding of a target that is no action of the module, a source of an unknown kind, and a table of an older SDK (`dk_module_key_bindings`, whose keys nothing reads any more).

use super::ModuleBindings;
use crate::package::bindings::module_tables::{ModuleMemory, TableAt, TableReason, TableRefusal};
use crate::package::bindings::reason::{Reason, Refusal, Table};
use core::ptr::NonNull;
use dkheader::name_hash;
use dkrt_abi::binding::ModuleId;
use dkrt_abi::image::{BaseRelocations, Head};
use dkrt_sdk::shortcuts::{
    ACTION_DEF_BYTES_V1, BINDING_DEF_BYTES, MODULE_ACTIONS, MODULE_BINDINGS,
};

pub(super) const ACTIONS: u32 = name_hash("dk_module_actions");
const ACTIONS_COUNT: u32 = name_hash("dk_module_actions_count");
pub(super) const BINDINGS: u32 = name_hash("dk_module_bindings");
const BINDINGS_COUNT: u32 = name_hash("dk_module_bindings_count");
/// The table `dk_module_bindings` replaced. An older packer exported it only when it had entries.
const REPLACED: u32 = name_hash("dk_module_key_bindings");

/// One table a module declares: its exports, the most entries a module may have and the least an entry is.
pub(super) struct Declared {
    names: (u32, u32),
    limit: u32,
    least: u32,
}

impl Declared {
    /// The table in `memory` that the `exports` name (`ModuleMemory::table`).
    pub(super) fn find(
        &self,
        memory: &ModuleMemory,
        exports: &[u8],
    ) -> Result<TableAt, TableRefusal> {
        memory.table(exports, self.names, self.limit, self.least)
    }
}

pub(super) const ACTION_TABLE: Declared = Declared {
    names: (ACTIONS, ACTIONS_COUNT),
    limit: MODULE_ACTIONS,
    least: ACTION_DEF_BYTES_V1,
};
pub(super) const BINDING_TABLE: Declared = Declared {
    names: (BINDINGS, BINDINGS_COUNT),
    limit: MODULE_BINDINGS,
    least: BINDING_DEF_BYTES,
};

impl From<TableRefusal> for Refusal {
    fn from(refused: TableRefusal) -> Refusal {
        let table = match refused.table() {
            ACTIONS => Table::Actions,
            _ => Table::Bindings,
        };
        let reason = match refused.reason() {
            TableReason::NotWhole => Reason::NotWhole,
            TableReason::OverLimit => Reason::OverLimit,
            TableReason::BadStride => Reason::BadStride,
            TableReason::OutsideImage => Reason::OutsideImage,
        };
        Refusal::of(table, refused.entry(), reason)
    }
}

impl ModuleBindings {
    /// The view of the tables of the module whose id is `module`, whose image (code, data and bss) is the `len` bytes at `image`, placed at the device address `base`, with the
    /// `EXPORTS` items of its header table in `exports`. A module with no table, or tables of no entries, gives an empty view.
    ///
    /// # Safety
    /// The `len` bytes at `image` are readable for as long as the value, or a copy of it, is used.
    pub(crate) unsafe fn parse(
        module: ModuleId,
        image: NonNull<u8>,
        base: u32,
        len: u32,
        exports: &[u8],
    ) -> Result<ModuleBindings, Refusal> {
        ModuleBindings::read(module, ModuleMemory::of(image, base, len), exports)
    }

    /// `parse` of a module file that is not placed yet (`ModuleMemory::staged`), for a reload's check before the old module goes. The view reads the staged file: it is
    /// for judging only and is never published.
    ///
    /// # Safety
    /// `head` and `sections` of `dkrt_abi::image` accepted the file at `file`, which stays readable for as long as the value, or a copy of it, is used.
    pub(crate) unsafe fn parse_staged(
        module: ModuleId,
        file: *const u8,
        head: &Head,
        exports: &[u8],
    ) -> Result<ModuleBindings, Refusal> {
        let image = NonNull::new_unchecked(file.add(head.image_off as usize) as *mut u8);
        let memory = ModuleMemory::staged(
            image,
            head.image_size,
            head.image_size + head.bss,
            BaseRelocations::of(file, head),
        );
        ModuleBindings::read(module, memory, exports)
    }

    fn read(
        module: ModuleId,
        memory: ModuleMemory,
        exports: &[u8],
    ) -> Result<ModuleBindings, Refusal> {
        let mut view = ModuleBindings {
            module,
            memory,
            actions: TableAt::NONE,
            bindings: TableAt::NONE,
        };
        if view.memory.export(exports, REPLACED).is_some() {
            return Err(Refusal::of(Table::Bindings, None, Reason::Replaced));
        }
        view.actions = ACTION_TABLE.find(&view.memory, exports)?;
        for i in 0..view.actions.count() {
            let item = view.action_at(i)?.item;
            if (0..i).any(|j| view.action_id(j) == Some(item)) {
                return Err(Refusal::of(Table::Actions, Some(i), Reason::BadId));
            }
        }
        view.bindings = BINDING_TABLE.find(&view.memory, exports)?;
        for i in 0..view.bindings.count() {
            let target = view.binding_at(i)?.target();
            if view.action(target).is_none() {
                return Err(Refusal::of(Table::Bindings, Some(i), Reason::BadId));
            }
        }
        Ok(view)
    }
}
