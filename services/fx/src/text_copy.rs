//! The two copies of the service's name and tab strings: `copy_text` (a counted run of bytes) and `copy_cstr` (a NUL terminated string into a zeroed buffer).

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

/// The text at `src` (up to `max` bytes, NUL terminated) into `dst`, the rest of `dst` zero; the last byte of `dst` stays 0.
///
/// # Safety
/// `src` is readable up to its NUL or for `max` bytes, whichever comes first.
pub(crate) unsafe fn copy_cstr(dst: &mut [u8], src: *const u8, max: usize) {
    let mut i = 0;
    while i < dst.len() {
        dst[i] = 0;
        i += 1;
    }
    i = 0;
    while i < max && i + 1 < dst.len() && *src.add(i) != 0 {
        dst[i] = *src.add(i);
        i += 1;
    }
}
