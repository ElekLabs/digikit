//! `LiveWatch`: what one job of the runtime's live job does to the loaded content modules. The job's state names no module, so the watch keeps which modules were loaded when it first
//! saw the job running; a job tears a module down some passes after it was queued. So an unload, which the user asked for, is told from a reload whose load was refused.
use crate::current_project::MODULES_MAX;
use crate::env::{Env, ModuleId};
use dkrt_sdk::OK;

/// A job that ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct JobEnd {
    pub serial: u32,
    pub op: u32,
    pub result: i32,
}

/// The job under watch. All-zero bytes are its start state (no job).
pub struct LiveWatch {
    running: bool,
    serial: u32,
    op: u32,
    /// The id hashes of the modules that were loaded when the job was first seen.
    before: [u32; MODULES_MAX],
    count: usize,
}

impl LiveWatch {
    pub const fn new() -> LiveWatch {
        LiveWatch {
            running: false,
            serial: 0,
            op: 0,
            before: [0; MODULES_MAX],
            count: 0,
        }
    }

    /// The end of the job under watch, once. The next job may be queued already: it has torn nothing down yet, so `lost` still answers for the one that ended, until `begin`.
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
            result: if same { job.result } else { job.done_result },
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
        self.count = 0;
        for record in 0..MODULES_MAX {
            if let Some(module) = env.loaded_module(record) {
                self.before[self.count] = module.id.hash();
                self.count += 1;
            }
        }
        Some(job.op)
    }

    /// Was module `id` loaded when the job started, and is it not loaded now?
    pub fn lost<E: Env + ?Sized>(&self, env: &E, id: &ModuleId) -> bool {
        self.before[..self.count].contains(&id.hash()) && env.find_loaded(id).is_none()
    }

    /// Did the job change what there is room for? It ended well, or a module that was loaded when it started is gone. A job that was refused before it changed anything did not.
    pub fn changed_room<E: Env + ?Sized>(&self, env: &E, end: JobEnd) -> bool {
        let loaded = |hash: u32| {
            (0..MODULES_MAX)
                .filter_map(|record| env.loaded_module(record))
                .any(|module| module.id.hash() == hash)
        };
        end.result == OK || self.before[..self.count].iter().any(|&hash| !loaded(hash))
    }
}

impl Default for LiveWatch {
    fn default() -> Self {
        Self::new()
    }
}
