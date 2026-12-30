//! `ModuleOwner`: the one name of a module that every layer shares: its record index in the loader plus one, in one byte (never 0). The runtime hands it to a service as `ConsumerId` (`attach`, `detach`),
//! core/ui keys everything it holds for a module by it (`dk_ui_open` makes the handle `dkrt_ctx_owner(ctx) + 1`), and core/ui reports it to the shortcuts service in `ui_top_page`. Anything that is not a
//! module (a core view's owner is the address of core/ui's token, 0 is no owner) is not a `ModuleOwner`: `from_key` refuses it, so a word is never cut to fit.

use core::num::NonZeroU8;

/// A module's owner id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct ModuleOwner(NonZeroU8);

impl ModuleOwner {
    /// The owner of the loaded record `record`; `None` when the id would not fit one byte.
    pub fn of_record(record: usize) -> Option<ModuleOwner> {
        ModuleOwner::from_key(record.checked_add(1)?)
    }

    /// The owner an owner key names (core/ui's `owner_of(ui)`: the same number as the id); `None` for 0 and for anything past one byte, such as the address that stands for a core module.
    pub fn from_key(key: usize) -> Option<ModuleOwner> {
        u8::try_from(key).ok().and_then(ModuleOwner::from_id)
    }

    /// The owner with this id; `None` for 0.
    pub const fn from_id(id: u8) -> Option<ModuleOwner> {
        match NonZeroU8::new(id) {
            Some(id) => Some(ModuleOwner(id)),
            None => None,
        }
    }

    /// The id (the `owner` of a binding, a `ConsumerId`).
    pub const fn id(self) -> u8 {
        self.0.get()
    }

    /// The owner key core/ui keeps (the same number, pointer sized).
    pub const fn key(self) -> usize {
        self.0.get() as usize
    }
}

#[cfg(test)]
mod tests;
