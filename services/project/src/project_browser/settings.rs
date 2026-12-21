//! `dk_project_settings`.
use super::browser::ProjectBrowser;
use super::peek::PeekAnswer;
use super::reply::Reply;
use super::request::SettingsRequest;
use super::setting::{read_page, Page, ProjectSetting};
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::store_name::SLOTS;
use dkrt_sdk::proto::E_AGAIN;
use dkrt_sdk::{E_CHANGED, E_NOT_FOUND};

impl ProjectBrowser {
    /// The saved settings of `module` in project `slot` from entry `cursor` on, into `out`: their number (`>= 0`), and in `next` the cursor of the following page, 0 when the module
    /// has no more. `version` is the write counter the caller saw in the project's summary: another counter answers `E_CHANGED` (the project changed since; nothing is written). The
    /// current project answers at once from its live image. Another slot is read in the background like `get`: `E_AGAIN` until its file was read (one page is kept, at most `PAGE_MAX`
    /// entries, so a page of another project can be shorter than `out`; a request for another module or cursor reads the file again), then the entries, or `E_NOT_FOUND` for a slot
    /// with no usable file and a module the project's module list does not hold.
    pub fn settings<E: Env + ?Sized>(
        &mut self,
        env: &E,
        current: &CurrentProject,
        request: &SettingsRequest,
        out: &mut [ProjectSetting],
        next: &mut u32,
    ) -> Reply {
        let SettingsRequest {
            slot,
            module,
            version,
            cursor,
        } = *request;
        *next = 0;
        if slot >= SLOTS {
            return Reply::status(E_NOT_FOUND);
        }
        if current.slot().index() == Some(slot) {
            let counter = current.file().map(|f| f.head.counter).unwrap_or(0);
            if counter != version {
                return Reply::status(E_CHANGED);
            }
            return Reply::status(
                match read_page(current.image_bytes(), module, cursor, out) {
                    Page::NoModule => E_NOT_FOUND,
                    Page::Entries { count, more } => {
                        if more {
                            *next = cursor + count as u32;
                        }
                        count as i32
                    }
                },
            );
        }
        let answer = self.peek.answer(slot, env);
        if answer == PeekAnswer::Gone {
            return Reply::status(E_NOT_FOUND);
        }
        if answer == PeekAnswer::Ready && self.peek.holds_page(module, cursor) {
            if self.peek.summary().counter != version {
                return Reply::status(E_CHANGED);
            }
            let Some((page, more)) = self.peek.page() else {
                return Reply::status(E_NOT_FOUND);
            };
            let count = page.len().min(out.len());
            let mut i = 0;
            while i < count {
                out[i] = page[i];
                i += 1;
            }
            if more || count < page.len() {
                *next = cursor + count as u32;
            }
            return Reply::status(count as i32);
        }
        // a read of another request (or a failed one waiting for its retry time) finishes first: the next call asks for this page
        if answer == PeekAnswer::Wanted {
            return Reply::status(E_AGAIN);
        }
        if env.slot_record(slot).is_none() {
            return Reply::status(E_NOT_FOUND);
        }
        self.peek.want_settings(slot, module, cursor);
        Reply::ask(slot)
    }
}
