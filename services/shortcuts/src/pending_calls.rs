//! `PendingCalls`: the calls the key events decided on and the UI pass has not made yet. The key hook runs inside the firmware's key walker and must not run module code, so it only
//! adds here; the UI pass (`Ticker::tick`) makes them.
use crate::chords::{Fire, KeyCall};
use dkrt_abi::core_api::CoreApi;

/// Calls that wait at once.
pub const PENDING_MAX: usize = 16;

/// One call that waits. All-zero bytes are a valid value (an `Action` of zeros).
#[derive(Clone, Copy)]
enum Call {
    /// An action that a binding fires.
    Action(Fire),
    /// A key of a module's mode.
    Key(KeyCall),
}

/// The calls, oldest first (a ring). All-zero bytes are the empty queue (`Shortcuts::start_in`).
pub struct PendingCalls {
    calls: [Option<Call>; PENDING_MAX],
    head: usize,
    len: usize,
}

impl PendingCalls {
    pub const fn new() -> PendingCalls {
        PendingCalls {
            calls: [None; PENDING_MAX],
            head: 0,
            len: 0,
        }
    }

    /// Remember a call for `run`. A full queue drops the call (a module that does not get its UI pass for 16 key events has other trouble).
    pub fn defer(&mut self, fire: Fire) {
        self.push(Call::Action(fire));
    }

    /// `defer` of a key of a module's mode. One queue for both, so a module hears them in the order of the keys.
    pub fn defer_key(&mut self, call: KeyCall) {
        self.push(Call::Key(call));
    }

    fn push(&mut self, call: Call) {
        if self.len < PENDING_MAX {
            let at = (self.head + self.len) % PENDING_MAX;
            self.calls[at] = Some(call);
            self.len += 1;
        }
    }

    /// Make the calls, in the order of the events (`on`, then `off` of a fast tap). Each call is taken out of the queue before it runs, and the core runs it as its module
    /// (`CoreApi::fire`, which does nothing for a target that is gone; `CoreApi::call_module` for a mode key). A call made for an earlier load of the module's file is dropped.
    pub fn run<C: CoreApi>(&mut self, core: &C) {
        while self.len > 0 {
            let call = self.calls[self.head].take();
            self.head = (self.head + 1) % PENDING_MAX;
            self.len -= 1;
            match call {
                Some(Call::Action(f)) if core.load_generation(f.owner) == f.generation => {
                    core.fire(f.target, f.index, f.down);
                }
                // SAFETY: `f` is code of the module `owner` as the mode's begin gave it; the core runs nothing for another load.
                Some(Call::Key(k)) => unsafe {
                    core.call_module(k.owner, k.generation, k.f, k.arg, k.index);
                },
                _ => {}
            }
        }
    }

    /// Calls that wait.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for PendingCalls {
    fn default() -> PendingCalls {
        PendingCalls::new()
    }
}
