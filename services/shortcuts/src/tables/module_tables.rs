//! `ModuleTables`: a view over the tables of one module that is attaching: the module's own `dk_module_actions` and `dk_module_bindings` (with their `_count` words), found through
//! its exports (`ModuleExports`) and read from the loaded image with the layout the SDK declares (`[limits.module_shortcuts]`, `dkrt_sdk::shortcuts::ACTION_DEF_*`, `BINDING_DEF_*`). The strings an entry
//! points to are absolute pointers once the module is loaded. The view keeps nothing: each verb reads again. Every read of the image goes through `ModuleMemory`, which refuses an address
//! outside the image and bss the core gave the consumer.
use super::module_exports::ModuleExports;
use super::module_memory::ModuleMemory;
use super::ModuleKeyBinding;
use crate::actions::Action;
use dkheader::{name_hash, name_hash_bytes};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::provider::{Consumer, Status};
use dkrt_sdk::shortcuts::binding_source;
use dkrt_sdk::shortcuts::{
    action_kind, ACTION_DEF_ARG, ACTION_DEF_BYTES_V1, ACTION_DEF_ID, ACTION_DEF_KIND,
    ACTION_DEF_LABEL, ACTION_DEF_MAX, ACTION_DEF_MIN, ACTION_DEF_OFF, ACTION_DEF_ON,
    ACTION_DEF_SCOPE, ACTION_LABEL_BYTES, BINDING_DEF_BYTES, BINDING_DEF_KEY_HOLD,
    BINDING_DEF_KEY_PRESS, BINDING_DEF_SOURCE, BINDING_DEF_TARGET, MODULE_ACTIONS, MODULE_BINDINGS,
};
use dkrt_sdk::{E_FORMAT, E_TABLE_FULL};

const ACTIONS: u32 = name_hash("dk_module_actions");
const ACTIONS_COUNT: u32 = name_hash("dk_module_actions_count");
const BINDINGS: u32 = name_hash("dk_module_bindings");
const BINDINGS_COUNT: u32 = name_hash("dk_module_bindings_count");

/// The least a table of actions may have as its stride: an entry is at least its version 1 size (`ACTION_DEF_BYTES_V1`, before `scope`), and a field appended after it reads as 0 in an entry that does not have it.
const ACTION_ENTRY_V1_BYTES: u32 = ACTION_DEF_BYTES_V1;
/// The same for a `dk_binding_def`.
const BINDING_ENTRY_V1_BYTES: u32 = BINDING_DEF_BYTES;
/// The most characters of an action's id or of the action a binding names (patchkit refuses a longer one).
const NAME_MAX: usize = 64;

/// A table of a module: the address of its first entry, the count and the stride (the `size` of the first entry).
struct Table {
    first: u32,
    count: u32,
    stride: u32,
}

/// The tables of the module `consumer` that is attaching to the service `core` runs. The core names the module by the selection index of the load (`CoreApi::boot_index`).
pub struct ModuleTables<'a, C: CoreApi> {
    core: &'a C,
    memory: ModuleMemory<'a, C>,
    owner: u8,
    base: u32,
}

impl<'a, C: CoreApi> ModuleTables<'a, C> {
    pub fn of(core: &'a C, consumer: &Consumer<'_>) -> ModuleTables<'a, C> {
        ModuleTables {
            core,
            memory: ModuleMemory::of(core, consumer.image()),
            owner: consumer.id().get(),
            base: consumer.base(),
        }
    }

    /// The table the exports `table` and `count` (name hashes) name. No export for the table is an empty table; a count over `limit` is `E_TABLE_FULL`; a table without its count,
    /// a stride under `least`, and a table that does not lie whole inside the module's image (`count * stride` bytes from the first entry) are a module that is damaged (`E_FORMAT`).
    fn table(
        &self,
        table: u32,
        count: u32,
        limit: u32,
        least: u32,
    ) -> Result<Option<Table>, Status> {
        let exports = ModuleExports::of(self.core, self.base)?;
        let Some(first) = exports.address_of(table) else {
            return Ok(None);
        };
        let count = self
            .memory
            .word(exports.address_of(count).ok_or(E_FORMAT)?)?;
        if count > limit {
            return Err(E_TABLE_FULL);
        }
        if count == 0 {
            return Ok(None);
        }
        let stride = self.memory.word(first)?;
        if stride < least {
            return Err(E_FORMAT);
        }
        // every entry lies inside the image before any is read
        self.memory
            .inside(first, count.checked_mul(stride).ok_or(E_FORMAT)?)?;
        Ok(Some(Table {
            first,
            count,
            stride,
        }))
    }

    /// The word at `field` of the entry at `at` whose `size` is `size`: a field appended after version 1 reads as 0 in an entry that does not have it (`scope` of an action).
    fn field(&self, at: u32, size: u32, field: u32) -> Result<u32, Status> {
        if size >= field + 4 {
            self.memory.word(at.checked_add(field).ok_or(E_FORMAT)?)
        } else {
            Ok(0)
        }
    }

    /// The halfword at `field` of the entry, 0 past the entry's `size`.
    fn half(&self, at: u32, size: u32, field: u32) -> Result<u16, Status> {
        if size >= field + 2 {
            self.memory.half(at.checked_add(field).ok_or(E_FORMAT)?)
        } else {
            Ok(0)
        }
    }

    /// The NUL terminated string at the absolute address `ptr`, at most `out.len()` characters, copied to `out`: its length. A null pointer, a string with no end within the
    /// limit, and one that leaves the module's image, are a module that is damaged (`E_FORMAT`); no byte past the limit or the image is read.
    fn text(&self, ptr: u32, out: &mut [u8]) -> Result<usize, Status> {
        if ptr == 0 {
            return Err(E_FORMAT);
        }
        self.memory.text(ptr, out)
    }

    /// The address of entry `i` of the table `t`, which `table` has checked lies whole inside the image (so `i * stride` and the sum cannot overflow for an `i` below the count).
    fn entry_at(t: &Table, i: u32) -> u32 {
        t.first + i * t.stride
    }

    /// Each action the module declares, with its callbacks. A module without the table has none.
    pub fn actions(&self, mut each: impl FnMut(Action)) -> Result<(), Status> {
        let Some(t) = self.table(
            ACTIONS,
            ACTIONS_COUNT,
            MODULE_ACTIONS,
            ACTION_ENTRY_V1_BYTES,
        )?
        else {
            return Ok(());
        };
        for i in 0..t.count {
            let at = Self::entry_at(&t, i);
            let size = t.stride;
            let mut name = [0u8; NAME_MAX];
            let n = self.text(self.field(at, size, ACTION_DEF_ID)?, &mut name)?;
            let id = name_hash_bytes(&name[..n]);
            let mut label = [0u8; ACTION_LABEL_BYTES - 1];
            let n = self.text(self.field(at, size, ACTION_DEF_LABEL)?, &mut label)?;
            let kind = self.field(at, size, ACTION_DEF_KIND)?;
            if kind != u32::from(action_kind::TRIGGER) && kind != u32::from(action_kind::VALUE) {
                return Err(E_FORMAT);
            }
            let range = (
                self.field(at, size, ACTION_DEF_MIN)? as i32,
                self.field(at, size, ACTION_DEF_MAX)? as i32,
            );
            let (on, off) = self.callbacks(at, size, kind)?;
            let scope = self.scope(at, size)?;
            each(Action::of(self.owner, id, &label[..n], kind, range, on, off).scoped(scope));
        }
        Ok(())
    }

    /// Each default binding of the module whose source is a key. A module without the table has none; a binding of another source is not this service's.
    pub fn key_bindings(&self, mut each: impl FnMut(ModuleKeyBinding)) -> Result<(), Status> {
        let Some(t) = self.table(
            BINDINGS,
            BINDINGS_COUNT,
            MODULE_BINDINGS,
            BINDING_ENTRY_V1_BYTES,
        )?
        else {
            return Ok(());
        };
        for i in 0..t.count {
            let at = Self::entry_at(&t, i);
            let size = t.stride;
            let mut name = [0u8; NAME_MAX];
            let n = self.text(self.field(at, size, BINDING_DEF_TARGET)?, &mut name)?;
            // the source is the first byte of its word
            if self.field(at, size, BINDING_DEF_SOURCE)? >> 24 != u32::from(binding_source::KEY) {
                continue;
            }
            each(ModuleKeyBinding::new(
                name_hash_bytes(&name[..n]),
                self.half(at, size, BINDING_DEF_KEY_HOLD)?,
                self.half(at, size, BINDING_DEF_KEY_PRESS)?,
            ));
        }
        Ok(())
    }

    /// The hash of the id of the page the entry's `scope` names: 0 (global) for a null pointer and for an entry of version 1, which has no such field. A scope that is not a string of the module's image, or is empty, is
    /// a module that is damaged (`E_FORMAT`).
    fn scope(&self, at: u32, size: u32) -> Result<u32, Status> {
        let ptr = self.field(at, size, ACTION_DEF_SCOPE)?;
        if ptr == 0 {
            return Ok(0);
        }
        let mut name = [0u8; NAME_MAX];
        let n = self.text(ptr, &mut name)?;
        if n == 0 {
            return Err(E_FORMAT);
        }
        Ok(name_hash_bytes(&name[..n]))
    }

    /// The `on` and `off` of the trigger the entry at `at` declares. The entry's `size` says which fields it has: an entry is at least its version 1 size, a field appended after
    /// version 1 reads as null in an entry that does not have it, and a field the entry has beyond what this reader knows is not read. A value action has none. A callback that is not null must lie inside the module's image and be even, else
    /// the module is damaged (`E_FORMAT`).
    fn callbacks(
        &self,
        at: u32,
        size: u32,
        kind: u32,
    ) -> Result<(Option<ModuleCallback>, Option<ModuleCallback>), Status> {
        if kind != u32::from(action_kind::TRIGGER) {
            return Ok((None, None));
        }
        let arg = self.field(at, size, ACTION_DEF_ARG)? as usize as *mut u8;
        let callback = |field: u32| -> Result<Option<ModuleCallback>, Status> {
            let f = self.field(at, size, field)?;
            if f == 0 {
                return Ok(None);
            }
            if f & 1 != 0 {
                return Err(E_FORMAT);
            }
            self.memory.inside(f, 1)?;
            // SAFETY: the word is an even address inside the module's loaded image, relocated when it loaded; the module is loaded now and owns it.
            Ok(unsafe { ModuleCallback::of(self.core, self.owner, dkrt_abi::dev_fn!(f), arg) })
        };
        Ok((callback(ACTION_DEF_ON)?, callback(ACTION_DEF_OFF)?))
    }
}
