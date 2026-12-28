use super::refused::{Refused, RefusedList};
use crate::steps::Steps;
use crate::PackageId;

/// What an operation did, in the order it did it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OperationReport {
    pub(super) brought_up: Steps,
    pub(super) taken_down: Steps,
    pub(super) refused: RefusedList,
    pub(super) pending: Option<PackageId>,
    pub(super) pending_task: Option<u32>,
    pub(super) dsp_pending: Steps,
    pub(super) attaching: Steps,
    pub(super) restart_needed: Steps,
}

impl OperationReport {
    /// The packages brought up.
    pub fn brought_up(&self) -> &Steps {
        &self.brought_up
    }

    /// The packages taken down: those of an unload or a reload, and the services a failed bring-up had started that nothing needed any more.
    pub fn taken_down(&self) -> &Steps {
        &self.taken_down
    }

    /// The packages that were not brought up and why: a cause comes before the packages that needed it.
    pub fn refused(&self) -> &[Refused] {
        self.refused.as_slice()
    }

    /// The packages whose DSP part is coming up (`PackageCode::start_dsp` answered `true`), in bring-up order. A failure of one is reported with
    /// [`PackageManager::take_down_closure`](super::PackageManager::take_down_closure).
    pub fn dsp_pending(&self) -> &Steps {
        &self.dsp_pending
    }

    /// The packages whose attach is not over (a service answered `Pending`): they are live, in `Attaching`, and [`PackageManager::step`](super::PackageManager::step) goes on
    /// with them. In a [`step`](super::PackageManager::step) report: those still waiting after this pass.
    pub fn attaching(&self) -> &Steps {
        &self.attaching
    }

    /// The packages that need a restart to be gone: rows that never became idle (they are in [`taken_down`](OperationReport::taken_down) and their memory is kept
    /// and counts as used), and packages whose way out did not end within the pass limit (they are not: they stay live and held).
    pub fn restart_needed(&self) -> &Steps {
        &self.restart_needed
    }

    /// The task a busy restore of the pending take-down waits for in this pass (its place in the port file's list).
    pub fn pending_task(&self) -> Option<u32> {
        self.pending_task
    }

    /// The package whose way out waits when the operation ended: [`PackageManager::step`](super::PackageManager::step) goes on with it and every other operation
    /// is refused until it is finished. `None` when nothing waits.
    pub fn pending(&self) -> Option<PackageId> {
        self.pending
    }
}
