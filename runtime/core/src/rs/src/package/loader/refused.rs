//! The record of a module that did not load: a selected module whose boot refused it still has its record in the index, so the story of the refusal outlives the load that failed.
use super::*;
use crate::package::records::{RecordBlock, Refusal};

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// Keep `refusal` for module `rec`, which did not load, in an image-less record (`RecordBlock::imageless`), one small block of the arena. A module that has a record already
    /// (it loaded, or an earlier pass kept one) keeps it. `E_NOMEM` when the arena has no room: the refusal's load status is reported as it is and the detail is dropped.
    pub(crate) unsafe fn keep_refusal(&mut self, rec: usize, refusal: Refusal) -> i32 {
        if rec >= REC_CEIL || records::module(rec).used != 0 || records::index().get(rec).is_some()
        {
            return OK;
        }
        match self.m.alloc(RecordBlock::imageless().bytes()) {
            Some(blk) => {
                enroll::enroll_imageless(rec, refusal, blk);
                OK
            }
            None => E_NOMEM,
        }
    }
}
