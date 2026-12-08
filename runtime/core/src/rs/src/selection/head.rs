//! The record this boot started from and the write that keeps it current: the boot counter and the flags change, the paths and the tail reference stay. The record is the head
//! only (`REC` holds at most `SEL_V1_PATHS` paths); a selection longer than that has its rest in a tail file that a counter write never touches.

use super::copies::write_copy;
use crate::platform::PLATFORM;
use dkrt_abi::platform::Platform;
use dkrt_sdk::sel::Record;
use dkrt_sdk::*;

/// The record this boot started from (or an empty one) and the bookkeeping the writes need.
pub(crate) static mut REC: Record = Record::empty();
pub(crate) static mut REC_VALID: bool = false;
pub(crate) static mut REC_COPY: u32 = 0;

/// Write the record with a changed counter/flags into the copy that is not the current one (the current one stays valid if
/// the write is cut).
pub(crate) unsafe fn update(r: Record, current_copy: u32, valid: bool) -> i32 {
    update_with(&PLATFORM, r, current_copy, valid)
}

/// `update` over a platform (the host tests drive it with `FakePlatform`).
pub(crate) unsafe fn update_with<P: Platform>(p: &P, mut r: Record, current_copy: u32, valid: bool) -> i32 {
    r.seq = if valid { r.seq.wrapping_add(1) } else { 1 };
    let target = if valid { 1 - current_copy } else { 0 };
    let e = write_copy(p, target, &r);
    if e == OK {
        REC = r;
        REC_VALID = true;
        REC_COPY = target;
    }
    e
}
