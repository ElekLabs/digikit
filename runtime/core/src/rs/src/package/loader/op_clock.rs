//! The number of the operation a boot or a live job runs as, for the lifecycle events (docs/INSTRUMENTATION.md "Lifecycle events").
//!
//! The clock counts the operations of one loader and says which one runs now. The operation that starts one enters it (a boot, the live job at each of its passes) and
//! leaves it at its end; the events of the manager's seams and of the installer's gate read the number from the loader they work on, so two operations never share a number
//! and no event reads another operation's.

/// The operations of one loader: how many were numbered, and the one running (0: none).
pub(crate) struct OpClock {
    last: u32,
    current: u32,
    /// The running operation logs nothing (a retry of a pending take-down: its owner logs a note when the wait changes). A property of the operation, not a number.
    quiet: bool,
}

impl OpClock {
    pub(crate) const fn new() -> Self {
        OpClock {
            last: 0,
            current: 0,
            quiet: false,
        }
    }

    /// Number a new operation. It does not run until it enters.
    pub(crate) fn next(&mut self) -> u32 {
        self.last = self.last.wrapping_add(1).max(1);
        self.last
    }

    /// `op` runs now: the events of the seams carry its number.
    pub(crate) fn enter(&mut self, op: u32) {
        self.current = op;
        self.quiet = false;
    }

    /// The running operation turns quiet until it is left or `leave_quiet`.
    pub(crate) fn enter_quiet(&mut self) {
        self.quiet = true;
    }

    /// The running operation logs again.
    pub(crate) fn leave_quiet(&mut self) {
        self.quiet = false;
    }

    /// The running operation ended.
    pub(crate) fn leave(&mut self) {
        self.current = 0;
        self.quiet = false;
    }

    /// The number of the running operation (0: none).
    pub(crate) fn current(&self) -> u32 {
        self.current
    }

    /// Does the running operation log nothing (a quiet retry)?
    pub(crate) fn is_quiet(&self) -> bool {
        self.quiet
    }
}

#[cfg(test)]
mod tests;
