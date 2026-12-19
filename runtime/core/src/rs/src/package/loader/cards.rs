//! The card as the runtime's searches see it: the store listing and the read of one whole file. Every `Images` is one; the fakes of the host tests are others.
use super::{Images, Staged};
use dkrt_sdk::DkrtStoreEntry;

/// What the search needs of the card: the runtime's store listing (`prefix` NUL-terminated, files only, in path order) and the read of one whole file into
/// the staging buffer. Every `Images` is one (the real one lists and reads the store; the fakes of the host tests list and read a map).
pub trait Cards {
    unsafe fn list(&mut self, prefix: *const u8, out: *mut DkrtStoreEntry, max: u32) -> i32;
    unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32>;
}

impl<M: Images> Cards for M {
    unsafe fn list(&mut self, prefix: *const u8, out: *mut DkrtStoreEntry, max: u32) -> i32 {
        Images::list(self, prefix, out, max)
    }
    unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32> {
        Images::stage(self, path)
    }
}
