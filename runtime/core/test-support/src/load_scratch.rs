//! A load scratch block for a host test, as the loader lends one: 16-byte aligned, `bytes` long, and never freed (the collection that is laid over it holds slices of it).
use std::boxed::Box;
use std::vec;

/// A leaked, 16-aligned block of `bytes` zero bytes.
pub fn load_scratch(bytes: usize) -> &'static mut [u8] {
    let words: &'static mut [u128] = Box::leak(vec![0u128; bytes.div_ceil(16)].into_boxed_slice());
    // SAFETY: the words are `16 * len` initialised bytes, leaked, and `bytes` is at most that
    unsafe { core::slice::from_raw_parts_mut(words.as_mut_ptr() as *mut u8, bytes) }
}
