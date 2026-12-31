//! `ProjectWork` while the tasks of a piece of work run: prepare and post each, and take the end of its job.
use super::{ProjectWork, Stage};
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::project_work::clock::{is_busy, BusyVerdict, RETRY_MS};
use crate::project_work::job::StoreJob;
use crate::project_work::outcome::Outcome;
use crate::project_work::task::Prepared;

impl ProjectWork {
    /// Prepare the next task and post its job, or finish. A busy store waits for the retry time.
    pub(super) fn advance_run<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        job: &StoreJob,
    ) -> Option<Outcome<'static>> {
        if self.clock.must_wait(env.now_ms()) {
            return None;
        }
        let spec = loop {
            if self.run.finished() {
                self.clock.answered();
                self.run.log_end(env);
                self.stage = Stage::Idle;
                return self
                    .run
                    .data_after()
                    .map(|(slot, has_file)| Outcome::File { slot, has_file });
            }
            let prepared = self.run.current_mut().prepare(env, current, job.lend());
            if let Prepared::Job(spec) = prepared {
                break spec;
            }
            if let Prepared::Busy(status) = prepared {
                self.store_busy(env, status);
                return None;
            }
            if let Prepared::Failed(status) = prepared {
                self.run.abort(status);
            } else {
                self.run.next_task();
            }
        };
        if !job.post(env, spec) {
            // the job table was full: try the post again in a tenth of the retry time
            self.clock.hold_for(env.now_ms(), RETRY_MS / 10);
        }
        None
    }

    /// The store answered busy to the task being run: the same task again after a second; after 30 s one event and the data stays dirty for the next save.
    fn store_busy<E: Env + ?Sized>(&mut self, env: &mut E, status: i32) {
        if let BusyVerdict::GiveUp { waited, first } = self.clock.note_busy(env.now_ms()) {
            if first {
                self.run.log_deferred(env, status, waited);
            }
            self.run.abort(status);
        }
    }

    /// The job of the task being run ended with `status`.
    pub(super) fn job_ended<E: Env + ?Sized>(
        &mut self,
        env: &mut E,
        current: &mut CurrentProject,
        status: i32,
    ) {
        if self.stage != Stage::Running {
            return;
        }
        if status == dkrt_sdk::OK {
            if self.run.task_done(current) {
                self.clock.clear_deferred();
            }
            self.clock.answered();
            self.run.next_task();
        } else if is_busy(status) {
            self.store_busy(env, status);
        } else {
            // any other status ends the attempt: no retry loop; the data stays dirty
            self.run.abort(status);
        }
    }
}
