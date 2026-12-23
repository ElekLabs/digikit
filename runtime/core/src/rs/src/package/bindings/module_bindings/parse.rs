//! `ModuleBindings::parse`: the one rule that accepts a module's `dk_module_actions` and `dk_module_bindings` (with their `_count` words) in its loaded image, by the layout the SDK declares
//! (`[limits.module_shortcuts]`, `dkrt_sdk::shortcuts`; patchkit's pack-time reader checks the same table with the same numbers). Tables are found through the module's `EXPORTS` items.
//! Every entry is read once by the readers of `entries` that the accessors use; only the place of each table is kept, and no module code runs.
//!
//! The refusals are the packer's, read again on the loaded bytes (a file packed by an older patchkit, or damaged since): a table without its count or not whole in the image, a count
//! over the limit, a stride under the least, a string or callback outside the image, a kind that is not a trigger, a reserved field that is set, an action id given twice or a trigger
//! with no `on`, a binding of a target that is no action of the module, a source of an unknown kind, and a table of an older SDK (`dk_module_key_bindings`, whose keys nothing reads any more).

use super::{ModuleBindings, TableAt};
use crate::package::bindings::module_memory::ModuleMemory;
use crate::package::bindings::reason::{Reason, Refusal, Table};
use core::ptr::NonNull;
use dkheader::name_hash;
use dkrt_abi::binding::ModuleId;
use dkrt_sdk::shortcuts::{
    ACTION_DEF_BYTES_V1, BINDING_DEF_BYTES, MODULE_ACTIONS, MODULE_BINDINGS,
};

const ACTIONS: u32 = name_hash("dk_module_actions");
const ACTIONS_COUNT: u32 = name_hash("dk_module_actions_count");
const BINDINGS: u32 = name_hash("dk_module_bindings");
const BINDINGS_COUNT: u32 = name_hash("dk_module_bindings_count");
/// The table `dk_module_bindings` replaced. An older packer exported it only when it had entries.
const REPLACED: u32 = name_hash("dk_module_key_bindings");

/// Bytes of one `EXPORTS` item: u32 name hash, u32 image offset, big-endian.
const EXPORT_BYTES: usize = 8;

const _: () = assert!(MODULE_ACTIONS <= u8::MAX as u32 && MODULE_BINDINGS <= u8::MAX as u32);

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
        let mut view = ModuleBindings {
            module,
            memory: ModuleMemory::of(image, base, len),
            actions: TableAt::NONE,
            bindings: TableAt::NONE,
        };
        if view.export(exports, REPLACED).is_some() {
            return Err(Refusal::of(Table::Bindings, None, Reason::Replaced));
        }
        view.actions = view.table(
            exports,
            Table::Actions,
            (ACTIONS, ACTIONS_COUNT),
            MODULE_ACTIONS,
            ACTION_DEF_BYTES_V1,
        )?;
        for i in 0..u32::from(view.actions.count) {
            let item = view.action_at(i)?.item;
            if (0..i).any(|j| view.action_id(j) == Some(item)) {
                return Err(Refusal::of(Table::Actions, Some(i), Reason::BadId));
            }
        }
        view.bindings = view.table(
            exports,
            Table::Bindings,
            (BINDINGS, BINDINGS_COUNT),
            MODULE_BINDINGS,
            BINDING_DEF_BYTES,
        )?;
        for i in 0..u32::from(view.bindings.count) {
            let target = view.binding_at(i)?.target();
            if view.action(target).is_none() {
                return Err(Refusal::of(Table::Bindings, Some(i), Reason::BadId));
            }
        }
        Ok(view)
    }

    /// The table the exports `table` and `count` name. No export for the table, or a count of 0, is no table; a count over `limit`, a table without its count, a stride under
    /// `least` and a table that does not lie whole inside the image are refused.
    fn table(
        &self,
        exports: &[u8],
        which: Table,
        (table, count): (u32, u32),
        limit: u32,
        least: u32,
    ) -> Result<TableAt, Refusal> {
        let whole = Refusal::of(which, None, Reason::NotWhole);
        let Some(first) = self.export(exports, table) else {
            return Ok(TableAt::NONE);
        };
        let count = self
            .memory
            .word(self.export(exports, count).ok_or(whole)?)
            .ok_or(whole)?;
        if count > limit {
            return Err(Refusal::of(which, None, Reason::OverLimit));
        }
        if count == 0 {
            return Ok(TableAt::NONE);
        }
        let stride = self.memory.word(first).ok_or(whole)?;
        if stride < least {
            return Err(Refusal::of(which, None, Reason::BadStride));
        }
        // every entry lies inside the image before any is read
        self.memory
            .inside(first, count.checked_mul(stride).ok_or(whole)?)
            .ok_or(whole)?;
        Ok(TableAt {
            first,
            stride,
            count: count as u8,
        })
    }

    /// The address in the loaded image of the export named by `name` (its hash): an offset from the image, no flag bits.
    fn export(&self, exports: &[u8], name: u32) -> Option<u32> {
        exports.chunks_exact(EXPORT_BYTES).find_map(|item| {
            let word = |at: usize| {
                u32::from_be_bytes([item[at], item[at + 1], item[at + 2], item[at + 3]])
            };
            (word(0) == name).then(|| self.memory.base().wrapping_add(word(4)))
        })
    }
}
