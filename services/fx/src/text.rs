//! `copy_text`: the byte copy of the name and tab strings of a record into the service's own buffers.

/// Copy `n` bytes from `src` to `dst`, one at a time (a loop, so the file needs no `memcpy` import).
///
/// # Safety
/// `src` is readable and `dst` writable for `n` bytes, and the two do not overlap.
pub(crate) unsafe fn copy_text(dst: *mut u8, src: *const u8, n: usize) {
    let mut i = 0;
    while i < n {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
}
