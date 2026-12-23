//! `ProjectWork::step`: one step of the work in a pass.
use super::{ProjectWork, Stage};
use crate::current_project::{CurrentProject, LIVE_MIRROR};
use crate::dkp::Room;
use crate::env::Env;
use crate::project_work::job::StoreJob;
use crate::project_work::outcome::Outcome;
use crate::project_work::plan;
use crate::project_work::queue::Work;
use crate::project_work::task::Task;
use crate::project_work::writer::JobPoll;

impl ProjectWork {
    /// Finish a job that ended, then advance the stage: ask the queue, poll the listing or post the next task. Never blocks: a listing is polled, a write is a job. When a piece of work
    /// ended that changes what the Project Manager shows, the outcome says what. `room` is what a module list recorded by a save may fill.
    pub fn step<'a, E: Env + ?Sized>(
        &'a mut self,
        env: &mut E,
        current: &mut CurrentProject,
        job: &StoreJob,
        room: Room,
    ) -> Option<Outcome<'a>> {
        if !self.take_job_end(env, current, job) {
            return None;
        }
        if self.stage == Stage::Idle {
            self.retry_failed_load(env, current);
            self.start_next_work(env, current, job);
            None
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

    /// A failed load is asked again every `LOAD_RETRY_MS`, when no live operation stages.
    fn retry_failed_load<E: Env + ?Sized>(&mut self, env: &E, current: &mut CurrentProject) {
        if env.live_op() != 0 {
            return;
        }
        if let Some(slot) = current.load_retry(env.now_ms()) {
            self.queue.add_retry(slot);
        }
    }

    /// Start the next piece of work the queue offers; work that was put back waits for its retry time.
    fn start_next_work<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        job: &StoreJob,
    ) {
        if self.clock.must_wait(env.now_ms()) {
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
        } else if let Work::Bridge = work {
            self.run.begin();
            current.bridge_started();
            let records = (
                current
                    .slot()
                    .index()
                    .and_then(|slot| env.slot_record(slot)),
                env.slot_record(LIVE_MIRROR),
            );
            plan::plan_bridge(&current.view(), records, &mut self.run);
            if !self.run.finished() {
                self.stage = Stage::Running;
            }
        } else if let Work::Leave { setter_value } = work {
            self.run.begin();
            if let Some(path) = current.stale_bridge(env) {
                self.run.push(Task::Delete { path });
            }
            current.leave(env, job.lend(), setter_value);
            if !self.run.finished() {
                self.stage = Stage::Running;
            }
        }
    }
}
