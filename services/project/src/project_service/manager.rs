//! The calls of the Project Manager (`dk_project_list`, `get`, `modules`, `settings`, `read`): the browser answers, and the root queues the read of the file it asked for.
use super::{Host, ProjectService};
use crate::project_browser::{ProjectEntry, ProjectModule, ProjectSetting, ProjectSummary, Reply};

impl<H: Host> ProjectService<H> {
    /// `dk_project_list`: the entries written to `out`.
    pub fn list(&self, first: u32, out: &mut [ProjectEntry]) -> usize {
        self.browser.list(&self.host, &self.current, first, out)
    }

    /// `dk_project_get`: `OK`, `E_AGAIN` while the read runs, `E_NOT_FOUND`.
    pub fn summary(&mut self, slot: u32, out: &mut ProjectSummary) -> i32 {
        let reply = self.browser.get(&self.host, &self.current, slot, out);
        self.asked(reply)
    }

    /// `dk_project_modules`: the modules written to `out` (their number), `E_AGAIN` while the read runs, `E_NOT_FOUND`.
    pub fn modules(&mut self, slot: u32, start: u32, out: &mut [ProjectModule]) -> i32 {
        let reply = self
            .browser
            .modules(&self.host, &self.current, slot, start, out);
        self.asked(reply)
    }

    /// `dk_project_settings`: the entries written to `out` (their number), `E_AGAIN` while the read runs, `E_NOT_FOUND`, `E_CHANGED` for another write counter.
    #[allow(clippy::too_many_arguments)]
    pub fn settings(
        &mut self,
        slot: u32,
        module: &[u8],
        version: u32,
        cursor: u32,
        out: &mut [ProjectSetting],
        next: &mut u32,
    ) -> i32 {
        let reply = self.browser.settings(
            &self.host,
            &self.current,
            slot,
            module,
            version,
            cursor,
            out,
            next,
        );
        self.asked(reply)
    }

    /// `dk_project_read`: the raw file bytes written to `out` (their number), `E_AGAIN` while the read runs, `E_NOT_FOUND`, `E_CHANGED` for another write counter.
    pub fn read(
        &mut self,
        slot: u32,
        version: u32,
        offset: u32,
        out: &mut [u8],
        total: &mut u32,
    ) -> i32 {
        let reply = self
            .browser
            .read(&self.host, slot, version, offset, out, total);
        self.asked(reply)
    }

    /// Queue the read of the file that a call asked for; the status for the caller.
    fn asked(&mut self, reply: Reply) -> i32 {
        if let Some(slot) = reply.asked() {
            self.work.add_peek(slot);
        }
        reply.code()
    }
}
