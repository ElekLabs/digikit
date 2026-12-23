//! `ModuleBindings::parse`: the one rule that reads a module's `dk_module_actions` and `dk_module_bindings` (with their `_count` words) from its loaded image, by the layout the SDK declares
//! (`[limits.module_shortcuts]`, `dkrt_sdk::shortcuts`; patchkit's pack-time reader checks the same table with the same numbers). Tables are found through the module's `EXPORTS` items.
//! Nothing is kept but what the value copies, and no module code runs. Every read goes through `ModuleMemory`.
//!
//! The refusals are the packer's, read again on the loaded bytes (a file packed by an older patchkit, or damaged since): a table without its count or not whole in the image, a count
//! over the limit, a stride under the least, a string or callback outside the image, a kind that is not a trigger, a reserved field that is set, an action id given twice or a trigger
//! with no `on`, a binding of a target that is no action of the module, and a source of an unknown kind.

use super::{Action, DefaultBinding, ModuleBindings, NO_ACTION, NO_BINDING};
use crate::package::bindings::module_memory::ModuleMemory;
use crate::package::bindings::reason::{Reason, Refusal, Table};
use crate::package::bindings::source::Source;
use core::ops::Range;
use dkheader::{name_hash, name_hash_bytes};
use dkrt_abi::binding::{ItemId, ModuleId, SourceKind};
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::shortcuts::{
    action_kind, binding_source, ACTION_DEF_ARG, ACTION_DEF_BYTES_V1, ACTION_DEF_ID,
    ACTION_DEF_KIND, ACTION_DEF_LABEL, ACTION_DEF_OFF, ACTION_DEF_ON, ACTION_DEF_RESERVED_A,
    ACTION_DEF_RESERVED_B, ACTION_DEF_RESERVED_C, ACTION_DEF_SCOPE, ACTION_LABEL_BYTES,
    BINDING_DEF_BYTES, BINDING_DEF_KEY_HOLD, BINDING_DEF_KEY_PRESS, BINDING_DEF_NUMBER,
    BINDING_DEF_SOURCE, BINDING_DEF_TARGET, MODULE_ACTIONS, MODULE_BINDINGS,
};

const ACTIONS: u32 = name_hash("dk_module_actions");
const ACTIONS_COUNT: u32 = name_hash("dk_module_actions_count");
const BINDINGS: u32 = name_hash("dk_module_bindings");
const BINDINGS_COUNT: u32 = name_hash("dk_module_bindings_count");

/// Bytes of one `EXPORTS` item: u32 name hash, u32 image offset, big-endian.
const EXPORT_BYTES: usize = 8;
/// The most characters of an action's id or of the action a binding names (patchkit refuses a longer one).
const NAME_MAX: usize = 64;

/// A table of a module: the address of its first entry, the count and the stride (the `size` of the first entry).
struct TableAt {
    first: u32,
    count: u32,
    stride: u32,
}

impl ModuleBindings {
    /// The tables of the module whose id is `module`, loaded at `image` (its code and bss), with the `EXPORTS` items of its header table in `exports`. A module with no table, or tables of
    /// no entries, gives an empty value.
    pub(crate) fn parse<C: CoreApi>(
        core: &C,
        module: ModuleId,
        image: Range<u32>,
        exports: &[u8],
    ) -> Result<ModuleBindings, Refusal> {
        let read = Reader {
            memory: ModuleMemory::of(core, image.clone()),
            base: image.start,
            exports,
        };
        let mut out = ModuleBindings {
            module,
            actions: [NO_ACTION; MODULE_ACTIONS as usize],
            action_count: 0,
            bindings: [NO_BINDING; MODULE_BINDINGS as usize],
            binding_count: 0,
        };
        read.actions(&mut out)?;
        read.bindings(&mut out)?;
        Ok(out)
    }
}

struct Reader<'a, C: CoreApi> {
    memory: ModuleMemory<'a, C>,
    base: u32,
    exports: &'a [u8],
}

impl<C: CoreApi> Reader<'_, C> {
    /// The address in the loaded image of the export named by `name` (its hash): an offset from the image, no flag bits.
    fn export(&self, name: u32) -> Option<u32> {
        self.exports.chunks_exact(EXPORT_BYTES).find_map(|item| {
            let word = |at: usize| {
                u32::from_be_bytes([item[at], item[at + 1], item[at + 2], item[at + 3]])
            };
            (word(0) == name).then(|| self.base.wrapping_add(word(4)))
        })
    }

    /// The table the exports `table` and `count` name. No export for the table is `None`, an empty table too; a count over `limit`, a table without its count, a stride under `least` and a
    /// table that does not lie whole inside the image are refused.
    fn table(
        &self,
        which: Table,
        (table, count): (u32, u32),
        limit: u32,
        least: u32,
    ) -> Result<Option<TableAt>, Refusal> {
        let whole = Refusal::of(which, None, Reason::NotWhole);
        let Some(first) = self.export(table) else {
            return Ok(None);
        };
        let count = self
            .memory
            .word(self.export(count).ok_or(whole)?)
            .ok_or(whole)?;
        if count > limit {
            return Err(Refusal::of(which, None, Reason::OverLimit));
        }
        if count == 0 {
            return Ok(None);
        }
        let stride = self.memory.word(first).ok_or(whole)?;
        if stride < least {
            return Err(Refusal::of(which, None, Reason::BadStride));
        }
        // every entry lies inside the image before any is read
        self.memory
            .inside(first, count.checked_mul(stride).ok_or(whole)?)
            .ok_or(whole)?;
        Ok(Some(TableAt {
            first,
            count,
            stride,
        }))
    }

    /// The word at `field` of the entry at `at` whose `size` is `size`: a field appended after version 1 reads as 0 in an entry that does not have it.
    fn field(&self, at: u32, size: u32, field: u32, bad: Refusal) -> Result<u32, Refusal> {
        if size >= field + 4 {
            self.memory.word(at + field).ok_or(bad)
        } else {
            Ok(0)
        }
    }

    /// The hash of the NUL terminated name that the pointer at `field` points to; a null pointer, an unended or outside string are refused.
    fn name(&self, at: u32, size: u32, field: u32, bad: Refusal) -> Result<u32, Refusal> {
        let ptr = self.field(at, size, field, bad)?;
        let mut name = [0u8; NAME_MAX];
        let n = self.memory.text(ptr, &mut name).ok_or(bad)?;
        Ok(name_hash_bytes(&name[..n]))
    }

    /// A callback word of a trigger: 0, or an even address inside the module's image.
    fn callback(&self, at: u32, size: u32, field: u32, bad: Refusal) -> Result<u32, Refusal> {
        let f = self.field(at, size, field, bad)?;
        if f != 0 && (f & 1 != 0 || self.memory.inside(f, 1).is_none()) {
            return Err(bad);
        }
        Ok(f)
    }

    fn actions(&self, out: &mut ModuleBindings) -> Result<(), Refusal> {
        let Some(t) = self.table(
            Table::Actions,
            (ACTIONS, ACTIONS_COUNT),
            MODULE_ACTIONS,
            ACTION_DEF_BYTES_V1,
        )?
        else {
            return Ok(());
        };
        for i in 0..t.count {
            let (at, size) = (t.first + i * t.stride, t.stride);
            let bad = |reason| Refusal::of(Table::Actions, Some(i), reason);
            let outside = bad(Reason::OutsideImage);
            let item = ItemId(self.name(at, size, ACTION_DEF_ID, outside)?);
            let mut label = [0u8; ACTION_LABEL_BYTES];
            let ptr = self.field(at, size, ACTION_DEF_LABEL, outside)?;
            self.memory
                .text(ptr, &mut label[..ACTION_LABEL_BYTES - 1])
                .ok_or(outside)?;
            if self.field(at, size, ACTION_DEF_KIND, outside)? != u32::from(action_kind::TRIGGER) {
                return Err(bad(Reason::NotTrigger));
            }
            for reserved in [
                ACTION_DEF_RESERVED_A,
                ACTION_DEF_RESERVED_B,
                ACTION_DEF_RESERVED_C,
            ] {
                if self.field(at, size, reserved, outside)? != 0 {
                    return Err(bad(Reason::ReservedSet));
                }
            }
            let scope = match self.field(at, size, ACTION_DEF_SCOPE, outside)? {
                0 => 0,
                _ => self.name(at, size, ACTION_DEF_SCOPE, outside)?,
            };
            let on = self.callback(at, size, ACTION_DEF_ON, outside)?;
            let off = self.callback(at, size, ACTION_DEF_OFF, outside)?;
            // the argument is the module's own address: it is handed back to the module, never read here
            let arg = self.field(at, size, ACTION_DEF_ARG, outside)?;
            if on == 0 || out.action(item).is_some() {
                return Err(bad(Reason::BadId));
            }
            out.actions[out.action_count] = Action {
                item,
                scope,
                label,
                on,
                off,
                arg,
            };
            out.action_count += 1;
        }
        Ok(())
    }

    fn bindings(&self, out: &mut ModuleBindings) -> Result<(), Refusal> {
        let Some(t) = self.table(
            Table::Bindings,
            (BINDINGS, BINDINGS_COUNT),
            MODULE_BINDINGS,
            BINDING_DEF_BYTES,
        )?
        else {
            return Ok(());
        };
        for i in 0..t.count {
            let (at, size) = (t.first + i * t.stride, t.stride);
            let bad = |reason| Refusal::of(Table::Bindings, Some(i), reason);
            let outside = bad(Reason::OutsideImage);
            let target = ItemId(self.name(at, size, BINDING_DEF_TARGET, outside)?);
            if out.action(target).is_none() {
                return Err(bad(Reason::BadId));
            }
            // the kind is the first byte of its word, and the four bytes of the code follow it at the key's offsets
            let kind = (self.field(at, size, BINDING_DEF_SOURCE, outside)? >> 24) as u8;
            let half = |field: u32| self.memory.half(at + field).ok_or(outside);
            let code = match kind {
                binding_source::KEY => {
                    let (hold, press) = (half(BINDING_DEF_KEY_HOLD)?, half(BINDING_DEF_KEY_PRESS)?);
                    [
                        (hold >> 8) as u8,
                        hold as u8,
                        (press >> 8) as u8,
                        press as u8,
                    ]
                }
                binding_source::CC | binding_source::NRPN | binding_source::NOTE => {
                    let number = half(BINDING_DEF_NUMBER)?;
                    [(number >> 8) as u8, number as u8, 0, 0]
                }
                _ => return Err(bad(Reason::UnknownSource)),
            };
            out.bindings[out.binding_count] = DefaultBinding {
                target,
                source: Source::new(SourceKind(kind), code),
            };
            out.binding_count += 1;
        }
        Ok(())
    }
}
