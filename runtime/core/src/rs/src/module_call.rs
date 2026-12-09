//! `ModuleCall`: module code runs as its module. The one owner of "enter module M, run its code, restore the source that ran before".
//!
//! While module code runs, `dlog::current_source` names the module: what it logs, the builder calls that check their handle against it and a fault record carry that
//! source. A call is the pair of `dlog::enter_module` and `dlog::leave_module`; `ModuleCall` holds the previous source and gives it back when it is dropped, so a caller cannot
//! skip the restore, and nested calls (a callback that makes another module's call) unwind in order.
use crate::dlog;

/// A running module call: the source and phase that were set before it.
pub(crate) struct ModuleCall {
    prev: u16,
}

impl ModuleCall {
    /// Set the module of record `idx` as the running source, in `phase` (`dlog::PHASE_*`).
    fn enter(idx: usize, phase: u8) -> ModuleCall {
        ModuleCall {
            prev: dlog::enter_module(idx, phase),
        }
    }

    /// Run `code` with the module of record `idx` as the source, in `phase`, then give the earlier source back and return what `code` returned.
    pub(crate) fn run<R>(idx: usize, phase: u8, code: impl FnOnce() -> R) -> R {
        let _call = ModuleCall::enter(idx, phase);
        code()
    }
}

impl Drop for ModuleCall {
    fn drop(&mut self) {
        dlog::leave_module(self.prev);
    }
}

#[cfg(test)]
mod tests;
