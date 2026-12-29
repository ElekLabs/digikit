//! `Paged`: the rows of one of the core's copy-out reads (`CoreApi::actions`, `bindings`), one after the other from a place on, a few at a time, so no reader holds the whole list.
use dkrt_abi::provider::Status;

/// Rows one call of the core copies.
const PAGE: usize = 4;

/// An iterator over the rows `read(from, out)` copies out. A read the core refuses ends it.
pub struct Paged<T: Copy, F: FnMut(u32, &mut [T]) -> Result<usize, Status>> {
    read: F,
    page: [T; PAGE],
    len: usize,
    at: usize,
    from: u32,
    done: bool,
}

impl<T: Copy, F: FnMut(u32, &mut [T]) -> Result<usize, Status>> Paged<T, F> {
    /// The rows from the `from`th on; `empty` fills the buffer before the first read.
    pub fn new(from: u32, empty: T, read: F) -> Paged<T, F> {
        Paged {
            read,
            page: [empty; PAGE],
            len: 0,
            at: 0,
            from,
            done: false,
        }
    }
}

impl<T: Copy, F: FnMut(u32, &mut [T]) -> Result<usize, Status>> Iterator for Paged<T, F> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        if self.at == self.len {
            if self.done {
                return None;
            }
            self.len = (self.read)(self.from, &mut self.page)
                .unwrap_or(0)
                .min(PAGE);
            self.at = 0;
            self.from += self.len as u32;
            self.done = self.len < PAGE;
            if self.len == 0 {
                return None;
            }
        }
        self.at += 1;
        Some(self.page[self.at - 1])
    }
}
