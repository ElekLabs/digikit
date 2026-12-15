//! `ModuleTables`: a view over the tables of one module that is attaching: the `ACTIONS` and `KEY_BINDINGS` items of its header table (`CoreApi::header_items`, copied by the core and
//! parsed here by `dkheader`) and, for each action, the callbacks in the module's own `dk_action_def` at `base + offset`, read with the layout the SDK declares
//! (`[limits.format]`, `dkheader::ACTION_DEF_*`). The view keeps nothing: each verb reads again.
use crate::actions::Action;
use dkheader::{
    tag, ActionItem, KeyBindingItem, ShortcutsTable, ACTION_BYTES, ACTION_DEF_ARG, ACTION_DEF_OFF,
    ACTION_DEF_ON, KEY_BINDING_BYTES, MODULE_ACTIONS, MODULE_KEY_BINDINGS,
};
use dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::provider::{Consumer, Status};
use dkrt_sdk::E_TABLE_FULL;

/// The tables of the module `consumer` that is attaching to the service `core` runs. The core names the module by the selection index of the load (`CoreApi::boot_index`).
pub struct ModuleTables<'a, C: CoreApi> {
    core: &'a C,
    at: u32,
    owner: u8,
    base: u32,
}

impl<'a, C: CoreApi> ModuleTables<'a, C> {
    pub fn of(core: &'a C, consumer: &Consumer<'_>) -> ModuleTables<'a, C> {
        ModuleTables {
            core,
            at: core.boot_index(),
            owner: consumer.id().get(),
            base: consumer.base(),
        }
    }

    /// The items of `tag` as the core copies them into `out` (the room of a module that is within the limits): the count; a module whose items do not fit is `E_TABLE_FULL`, as the
    /// planner never accepts a table over the limit and this one is then not the module the packer wrote.
    fn items(&self, tag: u16, out: &mut [u8]) -> Result<usize, Status> {
        self.core
            .header_items(self.at, tag, out)
            .map_err(|_| E_TABLE_FULL)
    }

    /// Each action the module declares, with its callbacks. A table the header does not carry is empty.
    pub fn actions(&self, mut each: impl FnMut(Action)) -> Result<(), Status> {
        let mut bytes = [0u8; MODULE_ACTIONS as usize * ACTION_BYTES];
        let n = self.items(tag::ACTIONS, &mut bytes)?;
        for item in ShortcutsTable::from_items(&bytes[..n * ACTION_BYTES], &[]).actions() {
            let (on, off) = self.callbacks(&item);
            each(Action::of(self.owner, &item, on, off));
        }
        Ok(())
    }

    /// Each default key binding the module declares.
    pub fn key_bindings(&self, mut each: impl FnMut(KeyBindingItem)) -> Result<(), Status> {
        let mut bytes = [0u8; MODULE_KEY_BINDINGS as usize * KEY_BINDING_BYTES];
        let n = self.items(tag::KEY_BINDINGS, &mut bytes)?;
        ShortcutsTable::from_items(&[], &bytes[..n * KEY_BINDING_BYTES])
            .key_bindings()
            .for_each(&mut each);
        Ok(())
    }

    /// The `on` and `off` of the trigger the entry of `item` declares. The entry's `size` says which fields it has: a field past it is null (an entry of an older SDK), and a
    /// field the entry has beyond what this reader knows is not read. A value action has none.
    fn callbacks(&self, item: &ActionItem) -> (Option<ModuleCallback>, Option<ModuleCallback>) {
        if item.kind() != dkheader::action_kind::TRIGGER {
            return (None, None);
        }
        let at = self.base.wrapping_add(item.at());
        // SAFETY: `at` is the module's own `dk_action_def`, inside its loaded image (the packer wrote the offset of that entry).
        let size = unsafe { self.core.rd(at) };
        let word = |field: u32| {
            if size >= field + 4 {
                // SAFETY: the entry holds the field (`size` covers it).
                unsafe { self.core.rd(at.wrapping_add(field)) }
            } else {
                0
            }
        };
        let arg = word(ACTION_DEF_ARG) as usize as *mut u8;
        let callback = |field: u32| {
            let f = word(field) as usize;
            if f == 0 {
                return None;
            }
            // SAFETY: the word is a callback of the module, relocated when it loaded; the module is loaded now and owns it.
            unsafe {
                ModuleCallback::of(
                    self.core,
                    self.owner,
                    core::mem::transmute::<usize, ModuleFn>(f),
                    arg,
                )
            }
        };
        (callback(ACTION_DEF_ON), callback(ACTION_DEF_OFF))
    }
}
