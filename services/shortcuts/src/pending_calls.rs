//! `PendingCalls`: the calls the key events decided on and the UI pass has not made yet. The key hook runs inside the firmware's key walker and must not run module code, so it only
//! adds here; the UI pass (`Ticker::tick`) makes them.
use crate::chords::Fire;
use dkrt_abi::core_api::CoreApi;

/// Calls that wait at once.
pub const PENDING_MAX: usize = 16;

/// The calls, oldest first (a ring). All-zero bytes are the empty queue (`Shortcuts::start_in`).
pub struct PendingCalls {
    calls: [Option<Fire>; PENDING_MAX],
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
        if self.len < PENDING_MAX {
            let at = (self.head + self.len) % PENDING_MAX;
            self.calls[at] = Some(fire);
            self.len += 1;
        }
    }

    /// Make the calls, in the order of the events (`on`, then `off` of a fast tap). Each call is taken out of the queue before it runs, and the core runs it as its module
    /// (`CoreApi::fire`, which does nothing for a target that is gone). A call made for an earlier load of the module's file is dropped.
    pub fn run<C: CoreApi>(&mut self, core: &C) {
        while self.len > 0 {
            let fire = self.calls[self.head].take();
            self.head = (self.head + 1) % PENDING_MAX;
            self.len -= 1;
            if let Some(f) = fire.filter(|f| core.load_generation(f.owner) == f.generation) {
                core.fire(f.target, f.index, f.down);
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
