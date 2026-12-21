//! `dk_project_modules`.
use super::browser::ProjectBrowser;
use super::peek::PeekAnswer;
use super::reply::Reply;
use super::summary::{ProjectModule, ProjectSummary};
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::store_name::SLOTS;
use dkrt_sdk::proto::E_AGAIN;
use dkrt_sdk::E_NOT_FOUND;

impl ProjectBrowser {
    /// The modules of project `slot`'s list from entry `start` on, into `out`: their number (`>= 0`, 0 at or past the end of the list). The list has no cap here: the summary holds
    /// the first page and `ProjectSummary::module_total` the count. The current project answers at once from its live image. Another slot is read in the background like `get`:
    /// `E_AGAIN` until its file was read (one read keeps at most `PAGE_MAX` modules, so a page of another project can be shorter than `out`: continue at `start` plus the number
    /// written until 0), then the modules, or `E_NOT_FOUND` for a slot with no usable file.
    pub fn modules<E: Env + ?Sized>(
        &mut self,
        env: &E,
        current: &CurrentProject,
        slot: u32,
        start: u32,
        out: &mut [ProjectModule],
    ) -> Reply {
        if slot >= SLOTS {
            return Reply::status(E_NOT_FOUND);
        }
        if current.slot().index() == Some(slot) {
            let (count, _) =
                ProjectSummary::read_modules(current.image_bytes(), start as usize, out);
            ProjectModule::mark_all_loaded(&mut out[..count], env);
            return Reply::status(count as i32);
        }
        let answer = self.peek.answer(slot, env);
        if answer == PeekAnswer::Gone {
            return Reply::status(E_NOT_FOUND);
        }
        if answer == PeekAnswer::Ready && self.peek.holds_modules(start) {
            let (page, _) = self.peek.modules();
            let count = page.len().min(out.len());
            out[..count].copy_from_slice(&page[..count]);
            ProjectModule::mark_all_loaded(&mut out[..count], env);
            return Reply::status(count as i32);
        }
        // a read of another request (or a failed one waiting for its retry time) finishes first: the next call asks for this page
        if answer == PeekAnswer::Wanted {
            return Reply::status(E_AGAIN);
        }
        if env.slot_record(slot).is_none() {
            return Reply::status(E_NOT_FOUND);
        }
        self.peek.want_modules(slot, start);
        Reply::ask(slot)
    }
}
