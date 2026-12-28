//! `LiveWatch`: the runtime's live job as it ends, once each job. The job's state names no module; a job tears a module down some passes after it was queued.
use crate::env::Env;
use dkrt_sdk::OK;

/// A job that ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JobEnd {
    pub serial: u32,
    pub op: u32,
    /// It may have changed what there is room for: it ended well or took a module down. A job that was refused before it changed anything did not.
    pub changed_room: bool,
}

/// The job under watch. All-zero bytes are its start state (no job).
pub struct LiveWatch {
    running: bool,
    serial: u32,
    op: u32,
}

impl LiveWatch {
    pub const fn new() -> LiveWatch {
        LiveWatch {
            running: false,
            serial: 0,
            op: 0,
        }
    }

    /// The end of the job under watch, once. When the next job is queued already, what the ended one took down is not told any more: it counts as a change.
    pub fn ended<E: Env + ?Sized>(&mut self, env: &E) -> Option<JobEnd> {
        let job = env.live_job();
        let same = job.serial == self.serial;
        if !self.running || (same && job.phase == 1) {
            return None;
        }
        self.running = false;
        Some(JobEnd {
            serial: self.serial,
            op: self.op,
            changed_room: !same || job.result == OK || job.torn,
        })
    }

    /// Watch a job that started to run: its operation, once.
    pub fn begin<E: Env + ?Sized>(&mut self, env: &E) -> Option<u32> {
        let job = env.live_job();
        if self.running || job.phase != 1 {
            return None;
        }
        self.running = true;
        self.serial = job.serial;
        self.op = job.op;
        Some(job.op)
    }
}

impl Default for LiveWatch {
    fn default() -> Self {
        Self::new()
    }
}
