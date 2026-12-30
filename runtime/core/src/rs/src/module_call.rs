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

/// The pair for a caller that cannot wrap its code in a closure because the call crosses the C ABI (`dkrt_owner_enter` and `dkrt_owner_leave`, which core/ui puts around a module's callback): enter record `idx`
/// in the callback phase and give back the source that ran before, as a word for `leave_detached`. An `idx` that is no record index (the source byte holds 255 records) changes nothing.
pub(crate) fn enter_detached(idx: usize) -> u32 {
    if idx >= u8::MAX as usize {
        return u32::from(dlog::current_source()) | u32::from(dlog::current_phase()) << 8;
    }
    let call = ModuleCall::enter(idx, dlog::PHASE_CALLBACK);
    let prev = call.prev;
    core::mem::forget(call);
    u32::from(prev)
}

/// Gives back what `enter_detached` returned.
pub(crate) fn leave_detached(prev: u32) {
    drop(ModuleCall { prev: prev as u16 });
}

impl Drop for ModuleCall {
    fn drop(&mut self) {
        dlog::leave_module(self.prev);
    }
}

#[cfg(test)]
mod tests;
