//! `ProjectWork` while a listing runs: the scan, the plan of what it found, and a refused listing.
use super::{save_fact, ProjectWork, Stage};
use crate::current_project::{Applied, CurrentProject};
use crate::dkp::{Ignore, Room, TOAST_SAVE_FAILED};
use crate::env::Env;
use crate::project_work::clock::{is_busy, BusyVerdict};
use crate::project_work::job::StoreJob;
use crate::project_work::outcome::Outcome;
use crate::project_work::plan;
use crate::project_work::scan::{ScanFor, ScanStep};
use dkrt_sdk::logk;

impl ProjectWork {
    /// One step of the listing; when it ended, plan the work of the slot and start its tasks.
    pub(super) fn advance_scan<'a, E: Env + ?Sized>(
        &'a mut self,
        env: &mut E,
        current: &mut CurrentProject,
        job: &StoreJob,
        room: Room,
    ) -> Option<Outcome<'a>> {
        let step = self.scan.step(env, current.open());
        if step == ScanStep::Waiting {
            return None;
        }
        if step == ScanStep::Dropped {
            self.clock.answered();
            self.stage = Stage::Idle;
            return None;
        }
        if let ScanStep::Refused(status) = step {
            return self.scan_refused(env, current, status, is_busy(status), job);
        }
        if self.scan.scan_for() == ScanFor::Index {
            // the whole folder was listed: the slots that have a file, nothing to read
            self.clock.answered();
            self.stage = Stage::Idle;
            return Some(Outcome::Listed(self.scan.found()));
        }
        if self.scan.scan_for() == ScanFor::Peek {
            return self.finish_peek(env, job);
        }
        let result = match self.scan.finish(env, job.lend()) {
            Ok(result) => result,
            Err(status) => {
                // a file the store did not give: asked again as a busy store is
                return self.scan_refused(env, current, status, true, job);
            }
        };
        self.clock.answered();
        self.run.begin();
        let slot = result.slot();
        if result.scan_for() == ScanFor::Save && result.record().is_some() {
            current.record_modules(env, room);
        }
        let plan = plan::plan(&result, &current.view(), &mut self.run);
        self.stage = Stage::Idle;
        if result.scan_for() == ScanFor::Save && plan.is_none() {
            // the hook could not read the live project: nothing is written, the file the slot has stays the one that matches
            save_fact::refuse(env, slot, Ignore::SaveNoRecord, 0);
        }
        let plan = plan?;
        if let Some(effect) = plan.effect {
            let applied = current.apply(env, job.lend(), effect);
            if let Applied::Refused(status) = applied {
                // the read of the winner's file was refused after the listing found it: the same answer as a refused listing
                return self.scan_refused(env, current, status, is_busy(status), job);
            }
            if applied == Applied::Vanished {
                return Some(Outcome::File {
                    slot,
                    has_file: false,
                });
            }
        }
        // the plan is made: its first task is posted in this pass
        self.stage = Stage::Running;
        self.advance_run(env, current, job)
    }

    /// The scan for a read of another project ended: no plan, no task; the result goes to the Project Manager.
    fn finish_peek<'a, E: Env + ?Sized>(
        &'a mut self,
        env: &mut E,
        job: &StoreJob,
    ) -> Option<Outcome<'a>> {
        match self.scan.finish(env, job.lend()) {
            Ok(result) => {
                self.clock.answered();
                self.stage = Stage::Idle;
                Some(Outcome::Peeked(result))
            }
            Err(_) => {
                // a read for the Project Manager is no project's failure: no log, no toast, no share of the busy clock; the next `get` asks again after a while
                self.stage = Stage::Idle;
                Some(Outcome::PeekFailed)
            }
        }
    }

    /// The store refused the listing, or it failed half way, or did not give a file, with `status`. With `again` (a busy store, a file the scan could not read) it is asked again
    /// after `RETRY_MS`, for up to `DEFER_MS`; then the work gives up: one DEFERRED event per deferral (`BusyClock`). Any other status is an answer: it logs IGNORED with the store reason and ends the work. A load that
    /// ends leaves the project failed (`CurrentProject::fail_load`: module writes go to the settings record only, the next save into the slot, setter call or retry loads it
    /// again) and warns, except for a slot that failed before: that refusal is not logged or warned again (it is a quiet retry or the same answer).
    pub(super) fn scan_refused<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        status: i32,
        again: bool,
        job: &StoreJob,
    ) -> Option<Outcome<'static>> {
        self.stage = Stage::Idle;
        if self.scan.scan_for() == ScanFor::Index {
            // the listing for the data bit is no project's work: no log, no toast, no share of the busy clock; it is asked again later
            self.queue.index_refused(env.now_ms());
            return None;
        }
        let slot = self.scan.slot();
        let load = self.scan.scan_for() == ScanFor::Load;
        if self.scan.scan_for() == ScanFor::Peek {
            // a read for the Project Manager is no project's failure: no log, no toast, no share of the busy clock; the next `get` asks again after a while
            return Some(Outcome::PeekFailed);
        }
        let repeat = load && current.failed_load() == Some(slot);
        if again {
            let BusyVerdict::GiveUp { waited, first } = self.clock.note_busy(env.now_ms()) else {
                self.queue.requeue(&self.scan, env);
                return None;
            };
            if first {
                env.log(
                    logk::PROJECT_DEFERRED,
                    [slot, status as u32, waited / 1000, 0, 0],
                );
            }
        } else if !repeat {
            env.log(
                logk::PROJECT_IGNORED,
                [slot, Ignore::Store as u32, status as u32, 0, 0],
            );
        }
        self.clock.answered();
        if !load {
            // a save, a clear or a paste is given up; after a save the project stays unsaved, and a load after this may replace it
            env.toast(TOAST_SAVE_FAILED);
        }
        if load {
            let now = env.now_ms();
            current.fail_load(env, job.lend(), slot, now);
            if !repeat {
                env.toast(Ignore::Store as u32);
            }
        }
        None
    }
}
