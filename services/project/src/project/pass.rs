//! `ProjectService::pass`: the one UI pass.
use super::{Host, ProjectService};
use crate::project_work::Outcome;

impl<H: Host> ProjectService<H> {
    /// One UI pass of the service (the last service phase, after the files tick and before the settings tick). The order of the work is fixed:
    ///
    /// 1. `begin_pass`: the host starts the pass (the clock, when the image has no block counter).
    /// 2. The hooks' record is taken, with interrupts masked and cleared in the same section.
    /// 3. `work.add`: the stock setter's slot is bound by the current project (it says whether its file must be read) and what the hooks recorded joins the queue.
    /// 4. `restore.step`: a new project replaces the list of modules to restore (and starts nothing in this pass); otherwise the next module of the list.
    /// 5. `work.step`: a job that ended is taken, then the stage advances: the queue is asked, the listing polled or the next task posted. A piece of work that changes what
    ///    the Project Manager shows says so, and the browser is told in the same pass.
    /// 6. The state bits are published for `dk_project_status`.
    pub fn pass(&mut self) {
        self.host.begin_pass();
        let job = self.host.job();
        let asked = self.host.hook_record().take(&self.host);
        self.work.add(&asked, &mut self.current, &self.host);
        self.restore.step(&mut self.host, &self.current);
        match self.work.step(&mut self.host, &mut self.current, job) {
            Some(Outcome::Listed(found)) => self.browser.listed(found),
            Some(Outcome::File { slot, has_file }) => self.browser.file_changed(slot, has_file),
            Some(Outcome::Peeked(result)) => {
                self.browser.peeked(&mut self.host, job.lend(), &result)
            }
            Some(Outcome::PeekFailed) => self.browser.gave_up(self.host.now_ms()),
            None => {}
        }
        let status = self.status();
        self.host.publish(status);
    }
}
