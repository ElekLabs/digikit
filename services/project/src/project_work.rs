//! The work on the card: what the hooks asked for, how it is listed, planned and done (docs/design/digikit-project.md sections 2 to 6, docs/design/project-structure.md).
//!
//! - [`ProjectWork`] (here; `add.rs`, `listing.rs`, `run.rs`, `step.rs`): the owner of the rest; one step of the work in a pass, which says what happened ([`Outcome`]).
//! - [`HookRecord`] (`pending.rs`): what the six hooks of the stock project paths recorded since the last tick.
//! - [`SaveFact`] (`save_fact.rs`): a stock save as it was at its exit; [`Events`](events::Events) (`events.rs`): the loads and saves in the order they happened.
//! - [`WorkQueue`] (`queue.rs`): the work the hooks asked for, in the order the tick starts it.
//! - [`SlotScan`] (`scan.rs`): the listing of the store for the files of one slot; it ends in a [`ScanResult`].
//! - `plan.rs`: pure planners from a scan result and a [`BoundView`](crate::current_project::BoundView) to tasks and an [`Effect`](crate::current_project::Effect).
//! - [`TaskRun`] (`task.rs`): the file operations of one piece of work and how far the run is; a [`Task`] prepares its own job.
//! - [`StoreJob`] (`job.rs`): the cell of the posted I/O job, outside the service: its phase word hands the job's data (the [`StoreWriter`] steps, the [`FileBuffer`]) between the
//!   UI task and the I/O task. The tick gets it as an argument.
//! - [`BusyClock`] (`clock.rs`): the retry, deferral and deferred state of a busy store.
//!
//! `ProjectWork`: the owner of what is to be done on the card.
mod add;
mod buffer;
mod clock;
mod events;
mod job;
mod listing;
mod outcome;
mod pending;
pub(crate) mod plan;
mod queue;
mod run;
mod save_fact;
mod scan;
mod slot_set;
mod step;
mod task;
mod writer;
pub use buffer::FileBuffer;
pub use clock::{is_busy, FIRST_RETRY_MS, RETRY_MS};
pub use job::StoreJob;
pub use outcome::Outcome;
pub use pending::{HookRecord, Pending};
pub use queue::INDEX_RETRY_MS;
pub(crate) use save_fact::SaveFact;
pub use scan::ScanResult;
pub use writer::{JobPoll, JobSpec, BUSY_RERUNS, IO_MORE};

use clock::BusyClock;
use queue::WorkQueue;
use scan::SlotScan;
use task::TaskRun;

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

/// A stock save that started and whose project's parts are not asked yet.
#[repr(u8)] // an explicit tag, so that `None` is all zero
#[derive(Clone, Copy)]
enum Start {
    None,
    Seen(SaveFact),
}

/// The queue of work the hooks asked for, the listing and the plan of the piece being done, its tasks and the clock of a busy store. It drives them from the root's pass (UI task); the
/// I/O task only runs the posted job's step. All zero is the initial state.
pub struct ProjectWork {
    queue: WorkQueue,
    stage: Stage,
    scan: SlotScan,
    run: TaskRun,
    clock: BusyClock,
    start: Start,
    /// The live stamp of the project whose data the image holds, kept while a load that was recorded has not replaced it.
    image_stamp: u32,
    /// The live stamp of the save the record part was last asked for: the save that writes must be that one.
    asked_stamp: u32,
}

impl ProjectWork {
    pub const fn new() -> ProjectWork {
        ProjectWork {
            queue: WorkQueue::new(),
            stage: Stage::Idle,
            scan: SlotScan::new(),
            run: TaskRun::new(),
            clock: BusyClock::new(),
            start: Start::None,
            image_stamp: 0,
            asked_stamp: 0,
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

    /// Has a load that was recorded not yet replaced the image?
    fn load_pending(&self) -> bool {
        self.queue.has_load()
            || (self.stage == Stage::Listing && self.scan.scan_for() == scan::ScanFor::Load)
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
