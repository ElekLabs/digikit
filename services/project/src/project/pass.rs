//! `ProjectService::pass`: the one UI pass.
use super::{Host, ProjectService};
use crate::project_work::Outcome;
use dkrt_sdk::{LIVE_RELOAD, LIVE_UNLOAD};

impl<H: Host> ProjectService<H> {
    /// One UI pass of the service (the last service phase, after the files tick and before the settings tick). The order of the work is fixed:
    ///
    /// 1. `begin_pass`: the host starts the pass (the clock, when the image has no block counter).
    /// 2. The hooks' record is taken, with interrupts masked and cleared in the same section.
    /// 3. `work.add`: the stock setter's slot is bound by the current project (it says whether its file must be read) and what the hooks recorded joins the queue.
    /// 4. `watch_live_job`: a live job that ended takes the modules the user unloaded out of the module list and may let the restore try again; a reload that starts keeps the
    ///    loaded modules in the list, so that one whose load is refused is remembered.
    /// 5. `restore.step`: a new project replaces the list of modules to restore (and starts nothing in this pass); otherwise the next module of the list.
    /// 6. `work.step`: a job that ended is taken, then the stage advances: when it is idle the queue is asked and the listing of the work it gave is started and polled in the same pass; a listing that ends posts the first task in
    ///    that pass; a run posts its next task. A save that is next in the queue, with its project bound, does not start before the part's `before_freeze` ran for that project: the step makes
    ///    the call due and waits (the file fires it before the next pass, outside the borrow), so the part's bytes are in the image before the save freezes it. The order is the call, the part's
    ///    own changes, the freeze. A piece of work that changes what
    ///    the Project Manager shows says so, and the browser is told in the same pass.
    /// 7. An image that became current makes the part's `installed` due (`RecordPart::image_installed`).
    /// 8. The state bits are published for `dk_project_status`.
    pub fn pass(&mut self) {
        self.host.begin_pass();
        let job = self.host.job();
        let asked = self.host.hook_record().take(&self.host);
        self.work.add(&asked, &mut self.current, &mut self.host);
        self.watch_live_job();
        self.restore.step(&mut self.host, &self.current);
        match self
            .work
            .step(&mut self.host, &mut self.current, job, &mut self.part)
        {
            Some(Outcome::Listed(found)) => self.browser.listed(found),
            Some(Outcome::File { slot, has_file }) => self.browser.file_changed(slot, has_file),
            Some(Outcome::Peeked(result)) => {
                self.browser.peeked(&mut self.host, job.lend(), &result)
            }
            Some(Outcome::PeekFailed) => self.browser.gave_up(self.host.now_ms()),
            None => {}
        }
        self.part.image_installed(self.current.epoch());
        let status = self.status();
        self.host.publish(status);
    }

    /// The end of the watched live job, then the start of the next one.
    fn watch_live_job(&mut self) {
        let room = self.part.room();
        if let Some(end) = self.watch.ended(&self.host) {
            if end.op == LIVE_UNLOAD {
                let watch = &self.watch;
                self.current
                    .update_modules(&mut self.host, room, &mut |env, id| !watch.lost(env, id));
            }
            if self.watch.changed_room(&self.host, end) {
                self.restore.job_ended(end.serial);
            }
        }
        if self.watch.begin(&self.host) == Some(LIVE_RELOAD) {
            self.current
                .update_modules(&mut self.host, room, &mut |_, _| true);
        }
    }
}
