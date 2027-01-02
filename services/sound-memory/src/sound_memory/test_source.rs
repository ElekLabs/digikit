//! A source for the tests: page `i` holds the byte `i`.
use crate::source::{ReadFailed, Scratch, Source, PAGE_BYTES};

#[derive(Clone, Copy)]
pub struct Bytes {
    pages: u32,
    next: u32,
    fail_at: Option<u32>,
}

impl Bytes {
    pub fn pages(pages: u32) -> Self {
        Bytes {
            pages,
            next: 0,
            fail_at: None,
        }
    }

    /// As `pages`, but the read of page `at` fails.
    pub fn failing(pages: u32, at: u32) -> Self {
        Bytes {
            fail_at: Some(at),
            ..Self::pages(pages)
        }
    }
}

impl Source for Bytes {
    fn next_page(
        &mut self,
        _: &mut Scratch,
        page: &mut [u8; PAGE_BYTES],
    ) -> Result<Option<u32>, ReadFailed> {
        if self.next == self.pages {
            return Ok(None);
        }
        if self.fail_at == Some(self.next) {
            return Err(ReadFailed);
        }
        page.fill(self.next as u8);
        self.next += 1;
        Ok(Some(self.next - 1))
    }
}
