//! `dk_project_get`.
use super::browser::ProjectBrowser;
use super::peek::PeekAnswer;
use super::reply::Reply;
use super::summary::ProjectSummary;
use crate::current_project::CurrentProject;
use crate::env::Env;
use crate::store_name::SLOTS;
use dkrt_sdk::proto::E_AGAIN;
use dkrt_sdk::{E_NOT_FOUND, OK};

impl ProjectBrowser {
    /// The summary of project `slot` into `out`. The current project is answered at once from its live image (`OK`). Another slot is read in the background: the first call queues the
    /// read of its file and answers `E_AGAIN`, the calls after it `E_AGAIN` until the read ended, then `OK`, or `E_NOT_FOUND` when the slot has no usable file (also a slot the firmware
    /// does not list). One summary is kept: a request for another slot replaces it. The `state` of a module is `MODULE_LOADED` or `MODULE_UNKNOWN` (the card is not read).
    pub fn get<E: Env + ?Sized>(
        &mut self,
        env: &E,
        current: &CurrentProject,
        slot: u32,
        out: &mut ProjectSummary,
    ) -> Reply {
        if slot >= SLOTS {
            return Reply::status(E_NOT_FOUND);
        }
        if current.slot().index() == Some(slot) {
            let counter = current.file().map(|f| f.head.counter).unwrap_or(0);
            out.read_image(current.image_bytes(), slot, counter);
            out.mark_loaded(env);
            return Reply::status(OK);
        }
        let answer = self.peek.answer(slot, env);
        if answer == PeekAnswer::Ready {
            *out = *self.peek.summary();
            out.mark_loaded(env);
            Reply::status(OK)
        } else if answer == PeekAnswer::Gone {
            Reply::status(E_NOT_FOUND)
        } else if answer == PeekAnswer::Wanted {
            Reply::status(E_AGAIN)
        } else if env.slot_record(slot).is_none() {
            Reply::status(E_NOT_FOUND)
        } else {
            self.peek.want(slot);
            Reply::ask(slot)
        }
    }
}
