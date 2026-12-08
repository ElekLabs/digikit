//! The selection: what the next boot loads. Two head copies on the card hold the record (`copies`: sequence number, CRC, the choice between them, the write that survives a cut);
//! a selection longer than the head holds has its rest in a tail file (`tail_file`) that the head names. `SelectionDraft` writes a selection, `BootSelection` is what the boot reads,
//! `SavedSelection` is the C ABI's view, and `head` keeps the record the boot started from for the counter writes.

mod boot_list;
mod copies;
mod draft;
mod head;
mod open_draft;
mod path_list;
mod saved;
mod tail_file;

pub(crate) use boot_list::BootSelection;
pub use copies::DKRT_SECBUF;
pub(crate) use copies::{current, current_with, Choice};
pub(crate) use draft::SelectionDraft;
pub(crate) use head::{update, update_with, REC, REC_COPY, REC_VALID};
pub(crate) use open_draft::OpenDraft;
pub(crate) use saved::SavedSelection;
