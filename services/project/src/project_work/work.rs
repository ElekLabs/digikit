//! `ProjectWork`: the owner of what is to be done on the card.
use super::clock::BusyClock;
use super::job::StoreJob;
use super::queue::WorkQueue;
use super::scan::SlotScan;
use super::task::TaskRun;

mod add;
mod listing;
mod run;
mod step;

/// What the work is doing. The data of each stage lives in the owner of that stage ([`ProjectWork::scan`], [`ProjectWork::run`]).
#[repr(u8)] // an explicit tag, so that Idle is all zero (a niche tag would not be)
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Nothing runs; the next step asks the queue.
    Idle,
    /// A listing runs (the scan).
    Listing,
    /// The tasks of a piece of work run one after the other (the task run).
    Running,
}

/// The queue of work the hooks asked for, the listing and the plan of the piece being done, its tasks and the clock of a busy store. It drives them from the root's pass (UI task); the
/// I/O task only runs the posted job's step. All zero is the initial state.
pub struct ProjectWork {
    queue: WorkQueue,
    stage: Stage,
    scan: SlotScan,
    run: TaskRun,
    clock: BusyClock,
}

impl ProjectWork {
    pub const fn new() -> ProjectWork {
        ProjectWork {
            queue: WorkQueue::new(),
            stage: Stage::Idle,
            scan: SlotScan::new(),
            run: TaskRun::new(),
            clock: BusyClock::new(),
        }
    }

    /// Is the store deferred (`dk_project_status`)?
    pub fn is_deferred(&self) -> bool {
        self.clock.is_deferred()
    }

    /// Carried over a reload: whether the store was deferred.
    pub fn restore_deferred(&mut self, deferred: bool) {
        self.clock.restore_deferred(deferred);
    }

    /// A slot's file is wanted for the Project Manager: read it when the stage is idle.
    pub fn add_peek(&mut self, slot: u32) {
        self.queue.add_peek(slot);
    }

    /// Is the work in a state that a copy can take over: no stage runs, no job is posted and nothing waits in the queue?
    pub fn can_carry(&self, job: &StoreJob) -> bool {
        self.stage == Stage::Idle && !job.is_posted() && self.queue.is_empty()
    }

    /// Is there work in progress (a stage that is not idle, or a job that was not taken)? For a host test that drives the service by hand.
    pub fn busy(&self, job: &StoreJob) -> bool {
        self.stage != Stage::Idle || job.is_posted()
    }
}

impl Default for ProjectWork {
    fn default() -> Self {
        Self::new()
    }
}
