//! [`ApplyRun`]: the one owner of the jobs of one apply: the unloads, then the loads, one at a time through the runtime's live job. It holds the store paths, not rows: a row is not stable across a scan.
//! It draws nothing and calls nothing but its [`Jobs`].

use crate::{Pending, Selection, MAX_ENTRIES};
use dkrt_sdk::{E_BUSY, LIVE_LOAD, LIVE_MORE, LIVE_UNLOAD, OK};

#[cfg(test)]
mod tests;

/// The bytes of a store path with its NUL.
pub const PATH_LEN: usize = 64;

/// The UI passes a queue may wait for the runtime's one job slot.
pub const BUSY_PASSES: u32 = 600;

/// The runtime's live job (`dkrt_live`, `dkrt_live_state`).
pub trait Jobs {
    /// Queues `op` (`LIVE_LOAD` or `LIVE_UNLOAD`, with `LIVE_MORE` but for the last) on `path`: `OK`, `E_BUSY` or a refusal.
    fn start(&mut self, op: u32, path: &[u8; PATH_LEN]) -> i32;
    /// The result of the queued job, or none while it runs.
    fn finished(&mut self) -> Option<i32>;
}

/// What an apply needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Safe mode is left by a restart, never by jobs.
    Restart,
    /// Nothing to load or unload: the selection is saved and that is all.
    Nothing,
    /// The run has jobs: poll it.
    Run,
}

/// What one pass did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyStep {
    /// No run.
    Idle,
    /// Nothing changed.
    Running,
    /// The row's word changed (it waits for the job slot, or its job was queued).
    Changed,
    /// A job ended well and another follows: scan again.
    Next,
    /// The last job ended well: scan again, the run is over.
    Done,
    /// A job was refused or failed: the run is over.
    Failed(i32),
}

/// What the running job does to its module, for the status word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Waiting,
    Loading,
    Unloading,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// The job at `pos` is to be queued.
    Start,
    /// It runs.
    Wait,
}

pub struct ApplyRun {
    paths: [[u8; PATH_LEN]; MAX_ENTRIES],
    ops: [u8; MAX_ENTRIES],
    count: usize,
    pos: usize,
    waits: u32,
    state: State,
}

impl ApplyRun {
    pub const fn new() -> ApplyRun {
        ApplyRun {
            paths: [[0; PATH_LEN]; MAX_ENTRIES],
            ops: [0; MAX_ENTRIES],
            count: 0,
            pos: 0,
            waits: 0,
            state: State::Idle,
        }
    }

    pub fn running(&self) -> bool {
        self.state != State::Idle
    }

    /// The jobs for the changes of `selection` (before it is marked saved), `path(i)` the store path of module `i`. A plan while a run is on changes nothing and answers [`Plan::Run`].
    pub fn plan<'a>(
        &mut self,
        selection: &Selection,
        safe: bool,
        path: impl Fn(usize) -> &'a [u8],
    ) -> Plan {
        if self.running() {
            return Plan::Run;
        }
        if safe {
            return Plan::Restart;
        }
        (self.count, self.pos, self.waits) = (0, 0, 0);
        // compares, not a `match`: see the crate's capi
        for unload in [true, false] {
            for i in 0..MAX_ENTRIES {
                let pending = selection.pending(i);
                if (unload && pending == Pending::Unload) || (!unload && pending == Pending::Load) {
                    let op = if unload { LIVE_UNLOAD } else { LIVE_LOAD };
                    self.add(op, path(i));
                }
            }
        }
        if self.count == 0 {
            return Plan::Nothing;
        }
        self.state = State::Start;
        Plan::Run
    }

    fn add(&mut self, op: u32, path: &[u8]) {
        let slot = &mut self.paths[self.count];
        for (i, to) in slot.iter_mut().enumerate() {
            *to = if i + 1 < PATH_LEN {
                path.get(i).copied().unwrap_or(0)
            } else {
                0
            };
        }
        self.ops[self.count] = op as u8;
        self.count += 1;
    }

    /// One UI pass.
    pub fn poll(&mut self, jobs: &mut impl Jobs) -> ApplyStep {
        if self.state == State::Idle {
            return ApplyStep::Idle;
        }
        let pos = self.pos;
        if self.state == State::Start {
            // one apply is one change: only its last job ends it (a service of an unloaded module may serve a module loaded next)
            let more = if pos + 1 < self.count { LIVE_MORE } else { 0 };
            let code = jobs.start(u32::from(self.ops[pos]) | more, &self.paths[pos]);
            if code == E_BUSY && self.waits + 1 < BUSY_PASSES {
                self.waits += 1;
                return if self.waits == 1 {
                    ApplyStep::Changed
                } else {
                    ApplyStep::Running
                };
            }
            if code != OK {
                return self.fail(code);
            }
            self.state = State::Wait;
            return ApplyStep::Changed;
        }
        let Some(result) = jobs.finished() else {
            return ApplyStep::Running;
        };
        if result != OK {
            return self.fail(result);
        }
        self.pos += 1;
        self.waits = 0;
        if self.pos >= self.count {
            self.state = State::Idle;
            return ApplyStep::Done;
        }
        self.state = State::Start;
        ApplyStep::Next
    }

    fn fail(&mut self, code: i32) -> ApplyStep {
        self.state = State::Idle;
        ApplyStep::Failed(code)
    }

    /// Ends the run (it cannot be polled).
    pub fn stop(&mut self) {
        self.state = State::Idle;
    }

    /// The path of the job the run is on, or of the one that ended it, NUL ended; none when the run had no job left.
    pub fn path(&self) -> Option<&[u8; PATH_LEN]> {
        (self.pos < self.count).then(|| &self.paths[self.pos])
    }

    /// The change a job of the run that has not ended makes to the module at `path` (without its NUL): the running one or one still to come.
    pub fn job_of(&self, path: &[u8]) -> Option<Pending> {
        if !self.running() {
            return None;
        }
        (self.pos..self.count)
            .find(|&i| is_path(&self.paths[i], path))
            .map(|i| {
                if u32::from(self.ops[i]) == LIVE_UNLOAD {
                    Pending::Unload
                } else {
                    Pending::Load
                }
            })
    }

    /// What the run does to the module at `path` now (`path` without its NUL).
    pub fn busy(&self, path: &[u8]) -> Option<Busy> {
        let current = self.path().filter(|_| self.running())?;
        if !is_path(current, path) {
            return None;
        }
        // compares, not a `match`: see the crate's capi
        if self.state == State::Start {
            (self.waits != 0).then_some(Busy::Waiting)
        } else if u32::from(self.ops[self.pos]) == LIVE_UNLOAD {
            Some(Busy::Unloading)
        } else {
            Some(Busy::Loading)
        }
    }
}

/// Whether the NUL ended `held` is `path`.
fn is_path(held: &[u8; PATH_LEN], path: &[u8]) -> bool {
    let len = held.iter().position(|&b| b == 0).unwrap_or(PATH_LEN);
    held[..len] == *path
}

impl Default for ApplyRun {
    fn default() -> Self {
        Self::new()
    }
}
