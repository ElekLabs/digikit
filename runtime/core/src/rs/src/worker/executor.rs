//! The executor of the job queue: which task runs the queue's flight. One per device, chosen once from the port declaration and never by a
//! device name.
//!
//! - `Stock`: the firmware's sample-loader worker, when the port declares it (`cf.samples.fn.worker.get` and `.queue` link to a function).
//!   DT2 and DN2.
//! - `Io`: the runtime's own I/O task (`io.rs`) otherwise, on a device whose firmware has no such worker (the Syntakt). The runtime creates
//!   that task on every device, so no device is left without an executor; a kernel that refuses the task shows as `Submit::Unavailable`
//!   at the first job, with its own status.
//!
//! Both run the same flight (`run_flight`), so the contract of the queue is the same on both.

/// Which task runs the flight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Executor {
    /// Not chosen yet.
    Unset,
    Stock,
    Io,
}

impl Executor {
    /// The executor of a device: the stock worker when the port declares it, else the I/O task.
    pub(super) fn choose(stock_declared: bool) -> Executor {
        if stock_declared {
            Executor::Stock
        } else {
            Executor::Io
        }
    }
}

/// What a submit did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Submit {
    /// The flight runs (or is queued) on its executor.
    Queued,
    /// The executor has no room now (all I/O slots in use): the job stays queued and the next UI pass asks again.
    Busy,
    /// The executor does not exist: the job ends with `E_NO_EXECUTOR`.
    Unavailable,
}
