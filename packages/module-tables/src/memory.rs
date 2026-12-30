//! [`Memory`]: how the words and texts of one module are read. An address is whatever the adapter's pointers hold: an image offset in a packed image, a device address in a loaded module.

use crate::Fault;

pub trait Memory {
    /// Do the `len` bytes at `at` all lie inside the image?
    fn contains(&self, at: u32, len: u32) -> bool;

    /// The big-endian word at `at`, as stored.
    fn word(&self, at: u32) -> Result<u32, Fault>;

    /// The word at `at` as a number. An adapter that knows which words are pointers refuses one.
    fn plain(&self, at: u32) -> Result<u32, Fault> {
        self.word(at)
    }

    /// The address the pointer word at `at` holds; `None` for a null pointer. What it points at is not checked.
    fn pointer(&self, at: u32) -> Result<Option<u32>, Fault>;

    /// The bytes of the NUL terminated text at the address `at`, without the NUL, at most `max` of them.
    fn text(&self, at: u32, max: usize) -> Result<&[u8], Fault>;

    /// Is `at` an address where a function of the module can be?
    fn is_code(&self, at: u32) -> bool;
}
