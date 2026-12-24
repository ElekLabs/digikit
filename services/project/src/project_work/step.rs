//! `ProjectWork::step`: one step of the work in a pass.
use super::{ProjectWork, Stage, Start};
use crate::current_project::CurrentProject;
use crate::dkp::{Ignore, TOAST_PART_NOT_SAVED};
use crate::env::Env;
use crate::project_work::job::StoreJob;
use crate::project_work::outcome::Outcome;
use crate::project_work::queue::Work;
use crate::project_work::scan::ScanFor;
use crate::project_work::writer::JobPoll;
use crate::record_part::RecordPart;
use dkrt_sdk::logk;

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

    /// A stock save started: the parts are asked for the project whose pair the entry recorded, as soon as the image is that project's (after a load that was recorded before the save
    /// has run). Stock is writing its own kits from RAM then, so this is before anything can replace them. A project in no slot is bound to the save's slot first, as stock has
    /// set its slot by then.
    fn ask_for_save<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        part: &mut RecordPart,
    ) {
        let Start::Seen(start) = self.start else {
            return;
        };
        if start.stamp() != 0 && current.open().image_stamp() != Some(start.stamp()) {
            return;
        }
        // the live record may lag behind the stamp: read it again while the save waits to be asked
        let start = start.read_again(env);
        self.start = Start::Seen(start);
        // a save into the slot whose load failed is skipped (it has no image of that project): nothing to ask
        if current.failed_load() == Some(start.slot()) {
            self.start = Start::None;
            return;
        }
        current.adopt_unbound(env, start.slot(), start.record(), start.stamp());
        if current.is_bound() {
            part.ask_freeze();
            self.asked_stamp = start.stamp();
            self.start = Start::None;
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
        // a save freezes the live image: it waits for the call that `ask_for_save` made due
        if part.freeze_is_due() && self.queue.save_is_next(current, env) {
            return;
        }
        let Some(work) = self.queue.next(current, env) else {
            return;
        };
        if let Work::Save(fact) = work {
            // the part's bytes are those of the save that asked: with another stamp the file holds the values of before this save, and the user is told
            if part.is_registered() && fact.stamp() != 0 && fact.stamp() != self.asked_stamp {
                let reason = Ignore::PartNotAsked as u32;
                env.log(
                    logk::PROJECT_IGNORED,
                    [fact.slot(), reason, fact.stamp(), 0, 0],
                );
                env.toast(TOAST_PART_NOT_SAVED);
            }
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
