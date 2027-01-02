//! `Source`: what gives the bytes of a fill, page by page, on the worker task. The source picks the order of the pages, and may read
//! ahead into the scratch buffer that the fill lends it.

/// The unit of the memory and of the link.
pub const PAGE_BYTES: usize = 4096;
pub const SCRATCH_BYTES: usize = 65536;

/// The read buffer of a fill. It starts on a 16-byte border, as a card read needs. All-zero bytes are valid (`.bss`).
#[repr(C, align(16))]
pub struct Scratch(pub [u8; SCRATCH_BYTES]);

/// The source could not read its bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ReadFailed;

pub trait Source: Copy {
    /// The next page: its index in the region, and its bytes in `page`. `None` when every page is out. `scratch` keeps its content
    /// between the calls of one fill.
    fn next_page(
        &mut self,
        scratch: &mut Scratch,
        page: &mut [u8; PAGE_BYTES],
    ) -> Result<Option<u32>, ReadFailed>;
}
