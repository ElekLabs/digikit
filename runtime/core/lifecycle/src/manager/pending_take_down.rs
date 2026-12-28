use crate::steps::Steps;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Op {
    Unload,
    Reload,
}

/// A take-down that stopped at a step that answered "not yet" and goes on in [`PackageManager::step`](super::PackageManager::step): what is left to take down,
/// in order, and for a reload what to bring back. A failed bring-up whose unwind stopped leaves one too (the failed package, then its orphans).
#[derive(Clone, Copy)]
pub(super) struct PendingTakeDown {
    pub(super) op: Op,
    pub(super) todo: Steps,
    pub(super) rebuild: Steps,
    pub(super) down: Steps,
    /// The packages of `down` whose memory is retained until restart (their rows are stuck).
    pub(super) retained: Steps,
}

impl PendingTakeDown {
    /// An unload of `todo`.
    pub(super) fn unload(todo: Steps) -> PendingTakeDown {
        PendingTakeDown {
            op: Op::Unload,
            todo,
            rebuild: Steps::new(),
            down: Steps::new(),
            retained: Steps::new(),
        }
    }
}
