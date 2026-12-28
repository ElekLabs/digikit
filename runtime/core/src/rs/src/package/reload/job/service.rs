//! The reload of a service in the live job: its one step after the checks and the drain.
use super::*;

impl Job {
    /// The UNLOAD step of a service reload: `Ops::reload_service` over the closure, asked again each pass until it is over. `OK` ends the job with the closure back
    /// from the new file. A refusal or failure ends it too: when no member went down (`Ops::abort` gives every member its tick back) the old service runs on,
    /// else the closure is down and the job says so (`torn`). Nothing is rolled back. While the manager ends the old copies the job has no budget of its own.
    pub(super) unsafe fn reload_service<O: Ops>(&mut self, o: &mut O) {
        match o.reload_service(self.rec, self.path.as_ptr()) {
            Change::Over(OK) => {
                self.torn = true;
                self.end(o, OK, true);
            }
            Change::Unchanged(E_BUSY) if !self.busy(o) => {}
            Change::Waiting => self.waiting = true,
            Change::Over(r) | Change::Unchanged(r) => {
                self.torn = !o.abort(self.rec);
                self.end(o, r, false);
            }
        }
    }
}
