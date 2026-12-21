//! The work on the card: what the hooks asked for, how it is listed, planned and done (docs/design/digikit-project.md sections 2 to 6, docs/design/project-structure.md).
//!
//! - [`HookRecord`] (`pending.rs`): what the five hooks of the stock project paths recorded since the last tick.
//! - [`WorkQueue`] (`queue.rs`): the work the hooks asked for, in the order the tick starts it.
//! - [`SlotScan`] (`scan.rs`): the listing of the store for the files of one slot; it ends in a [`ScanResult`].
//! - `plan.rs`: pure planners from a scan result and a [`BoundView`](crate::current_project::BoundView) to tasks and an [`Effect`](crate::current_project::Effect).
//! - [`TaskRun`] (`task.rs`): the file operations of one piece of work and how far the run is; a [`Task`] prepares its own job.
//! - [`StoreJob`] (`job.rs`): the cell of the posted I/O job, outside the service: its phase word hands the job's data (the [`StoreWriter`] steps, the [`FileBuffer`]) between the
//!   UI task and the I/O task. The tick gets it as an argument.
//! - [`BusyClock`] (`clock.rs`): the retry, deferral and deferred state of a busy store.
mod buffer;
mod clock;
mod job;
mod pending;
pub(crate) mod plan;
mod queue;
mod scan;
mod task;
mod writer;

pub use buffer::FileBuffer;
pub use clock::{is_busy, BusyClock, BusyVerdict, DEFER_MS, RETRY_MS};
pub use job::StoreJob;
pub use pending::{HookRecord, HookRecords, Pending};
pub use plan::Plan;
pub use queue::{Work, WorkQueue, INDEX_RETRY_MS, REC_WAIT_MS};
pub use scan::{ScanFor, ScanResult, ScanStep, SlotFile, SlotScan, SLOT_FILES_MAX};
pub use task::{Prepared, SaveEnd, Task, TaskRun, TASK_MAX};
pub use writer::{JobPoll, JobSpec, StoreWriter, BUSY_RERUNS, IO_MORE};
