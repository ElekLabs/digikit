//! `ProjectWork::step`: one step of the work in a pass.
use super::{ProjectWork, Stage};
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::project_work::job::StoreJob;
use crate::project_work::outcome::Outcome;
use crate::project_work::queue::Work;
use crate::project_work::scan::ScanFor;
use crate::project_work::writer::JobPoll;
use crate::record_part::RecordPart;

impl ProjectWork {
    /// Finish a job that ended, then advance the stage: ask the queue and poll the listing it started, poll the listing, or post the next task. Never blocks: a listing is polled, a write is a job. When a piece of work
    /// ended that changes what the Project Manager shows, the outcome says what. `part` is the record part: it gives the room that a module list recorded by a save may fill, and it is asked before a save freezes the image.
    pub fn step<'a, E: Env + ?Sized>(
        &'a mut self,
        env: &mut E,
        current: &mut CurrentProject,
        job: &StoreJob,
        part: &mut RecordPart,
    ) -> Option<Outcome<'a>> {
        let room = part.room();
        self.ask_for_save(env, current, part);
        if !self.take_job_end(env, current, job) {
            return None;
        }
        if self.stage == Stage::Idle {
            self.retry_failed_load(env, current);
            self.start_next_work(env, current, job, part);
            if self.stage != Stage::Listing {
                return None;
            }
            // the listing starts in the pass that started the work
            self.advance_scan(env, current, job, room)
        } else if self.stage == Stage::Listing {
            self.advance_scan(env, current, job, room)
        } else {
            self.advance_run(env, current, job)
        }
    }

    /// Take the end of the posted job. `false` while the job still runs.
    fn take_job_end<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        job: &StoreJob,
    ) -> bool {
        let polled = job.poll();
        if let JobPoll::Running = polled {
            return false;
        }
        if let JobPoll::Ended(status) = polled {
            self.job_ended(env, current, status);
        }
        true
    }

    /// A queued save of the live image: the part is asked in the first pass that sees it, not when its turn comes, for stock may load another project while the save waits (a busy
    /// store, a longer queue) and the kits are then that project's. A project in no slot is bound to the save's slot first. While a load runs the image is not the save's yet.
    fn ask_for_save<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        part: &mut RecordPart,
    ) {
        if self.stage == Stage::Listing && self.scan.scan_for() == ScanFor::Load {
            return;
        }
        let Some(fact) = self.queue.save_to_ask(current, env) else {
            return;
        };
        current.adopt_unbound(env, &fact);
        if current.is_bound() {
            part.ask_freeze();
            self.queue.asked();
        }
    }

    /// A failed load is asked again every `LOAD_RETRY_MS`, when no live operation stages.
    fn retry_failed_load<E: Env + ?Sized>(&mut self, env: &mut E, current: &mut CurrentProject) {
        if env.live_op() != 0 {
            return;
        }
        if let Some(slot) = current.load_retry(env.now_ms()) {
            self.queue.add_retry(slot, env);
        }
    }

    /// Start the next piece of work the queue offers; work that was put back waits for its retry time.
    fn start_next_work<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        job: &StoreJob,
        part: &mut RecordPart,
    ) {
        if self.clock.must_wait(env.now_ms()) {
            return;
        }
        // a save that starts freezes the live image: it waits for the call that `ask_for_save` made due
        if part.freeze_is_due() && self.queue.save_is_next(current, env) {
            return;
        }
        let Some(work) = self.queue.next(current, env) else {
            return;
        };
        if let Work::Save(fact) = work {
            self.scan.begin_save(fact);
            self.stage = Stage::Listing;
        } else if let Some((scan_for, slot)) = work.scan() {
            self.scan.begin(scan_for, slot);
            self.stage = Stage::Listing;
        } else if let Work::Leave { setter_value } = work {
            self.run.begin();
            current.leave(env, job.lend(), setter_value);
            if !self.run.finished() {
                self.stage = Stage::Running;
            }
        }
    }
}
