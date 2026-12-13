//! What the log says about a take-down that waits for a busy restore: one note when the wait starts or changes (the task it waits for, or its result) and one when it ends. The retry
//! of every UI pass is quiet (`QUIET_OP`); this owner keeps the last state it noted.
use dkrt_abi::package::PackageId;
use dkrt_sdk::{E_BUSY, OK};

/// The note a changed wait adds to the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Note {
    pub(super) package: PackageId,
    /// `E_BUSY`: still waiting; `OK`: the take-down ended; another code: it ended with that failure.
    pub(super) status: i32,
    /// The task a busy restore waits for (its place in the port file's list), else 0.
    pub(super) task: u32,
}

impl Note {
    pub(super) fn waiting(&self) -> bool {
        self.status == E_BUSY
    }
}

/// The last state of the pending take-down that was noted.
pub(super) struct PendingWatch {
    seen: Option<Note>,
}

impl PendingWatch {
    pub(super) const fn new() -> Self {
        PendingWatch { seen: None }
    }

    /// One retry of the take-down of `package` ended with `status` (`task`: what a busy restore waits for). The note to log, `None` when nothing changed since the last one.
    pub(super) fn observe(
        &mut self,
        package: PackageId,
        status: i32,
        task: Option<u32>,
    ) -> Option<Note> {
        let now = Note {
            package,
            status,
            task: if status == E_BUSY {
                task.unwrap_or(0)
            } else {
                0
            },
        };
        if self.seen == Some(now) {
            return None;
        }
        self.seen = if status == E_BUSY { Some(now) } else { None };
        Some(now)
    }

    /// The take-down the manager has pending now (`None` when none): a wait noted for another package, or for none, is over, whoever ended it. The next wait is noted anew.
    pub(super) fn follow(&mut self, pending: Option<PackageId>) {
        if self.seen.is_some_and(|n| Some(n.package) != pending) {
            self.seen = None;
        }
    }

    /// The take-down that is being waited for, as noted last; `None` when none waits.
    pub(super) fn waiting_for(&self) -> Option<PackageId> {
        self.seen.map(|n| n.package)
    }
}

#[cfg(test)]
mod tests;
