//! `ModuleScope`: the package's way to run module code as its module. The resident core's `ModuleCall` owns "enter module M, run its code, restore the source that ran
//! before"; this is the same pair reached through the resident facade (`resident::dlog::enter_module` and `leave_module`), held so that a package caller cannot skip the restore
//! and no package site pairs the two by hand. Phases are the facade's `PHASE_*`.
use crate::package::resident::dlog;

/// Module code of one record is running: the source and phase that were set before it, given back on drop.
pub(crate) struct ModuleScope {
    prev: u16,
}

impl ModuleScope {
    /// Make the module of record `idx` the running source, in `phase`.
    fn enter(idx: usize, phase: u8) -> ModuleScope {
        ModuleScope {
            prev: dlog::enter_module(idx, phase),
        }
    }

    /// Run `code` with the module of record `idx` as the source, in `phase`, then restore the earlier source and return what `code` returned.
    pub(crate) fn run<R>(idx: usize, phase: u8, code: impl FnOnce() -> R) -> R {
        let _scope = ModuleScope::enter(idx, phase);
        code()
    }
}

impl Drop for ModuleScope {
    fn drop(&mut self) {
        dlog::leave_module(self.prev);
    }
}

#[cfg(test)]
mod tests;
