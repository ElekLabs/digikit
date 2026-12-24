//! `PoolEvent`: an event the sample-pool adapter or the job task delivers to the service (how the owner takes one: `samples/reentry.rs`).
//!
//! The adapter's `dkpool_tick` (called first in `Tracks::tick`, which holds `&mut Samples`) fires `pool_done` and `pool_lost`. They reach the owner through the file's cell
//! as events (`Owner::post`): inside the tick they are queued and run after it returns, with the owner free again; outside a call they run at once.
use crate::peak_windows::PeakJob;

/// One pool event, as the adapter gave it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PoolEvent {
    /// Load `req` finished (`result` 0, E_POOL, E_READ or E_FORMAT).
    Done { req: u32, result: i32 },
    /// The backing was lost: all handles are invalid.
    Lost,
    /// A peak-window job ended (`PeakJob::end`): its window takes the result or starts the newer request. The pointer is the job's cell, a static of the service file.
    PeakDone { job: *const PeakJob },
}
