//! `ProjectService::pass`: the one UI pass.
use super::{Host, ProjectService};
use crate::project_work::Outcome;

impl<H: Host> ProjectService<H> {
    /// One UI pass of the service (the last service phase, after the files tick and before the settings tick). The order of the work is fixed:
    ///
    /// 1. `begin_pass`: the host starts the pass (the clock, when the image has no block counter).
    /// 2. The hooks' record is taken, with interrupts masked and cleared in the same section.
    /// 3. `work.add`: the stock setter's slot is bound by the current project (it says whether its file must be read) and what the hooks recorded joins the queue.
    ///    A stock save that was recorded makes the part's `before_freeze` due; the pass then stops here (the file fires the call before the next pass, outside the borrow), so the
    ///    part's bytes are in the image before the save's listing starts.
    /// 4. `restore.step`: a new project replaces the list of modules to restore (and starts nothing in this pass); otherwise the next module of the list.
    /// 5. `work.step`: a job that ended is taken, then the stage advances: when it is idle the queue is asked and the listing of the work it gave is started and polled in the same pass; a listing that ends posts the first task in
    ///    that pass; a run posts its next task. A piece of work that changes what
    ///    the Project Manager shows says so, and the browser is told in the same pass.
    /// 6. An image that became current makes the part's `installed` due (`RecordPart::image_installed`).
    /// 7. The state bits are published for `dk_project_status`.
    pub fn pass(&mut self) {
        self.host.begin_pass();
        let job = self.host.job();
        let asked = self.host.hook_record().take(&self.host);
        self.work.add(&asked, &mut self.current, &mut self.host);
        if asked.saved.is_some() && self.current.is_bound() {
            self.part.save_recorded();
        }
        if self.part.holds_pass() {
            // the part brings its bytes up to date first (the file fires the call before the next pass, outside the borrow); nothing else happens to the image meanwhile
            let status = self.status();
            self.host.publish(status);
            return;
        }
        self.restore.step(&mut self.host, &self.current);
        match self
            .work
            .step(&mut self.host, &mut self.current, job, self.part.room())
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
}
