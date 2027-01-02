//! `Pages`: the free 4 KiB pages of a DDR range of the DSP, first fit. No content ever moves.
use crate::source::PAGE_BYTES;

/// At most `HELD` reservations leave `HELD + 1` holes; one spare.
pub const HELD: usize = 64;
const EXTENTS: usize = HELD + 2;
/// The page index of the wire tag has 20 bits.
const MAX_PAGES: u32 = 1 << 20;
/// The end of the last stock write seen (finding 106); a range starts at or above it.
const STOCK_END: u32 = 0x8053_1000;
/// DDR's physical range, and the DSP's normal-word alias of it (finding 99).
const PHYS: u32 = 0x8000_0000;
const PHYS_END: u32 = 0xa000_0000;
const NW32_BASE: u32 = 0x1000_0000;

/// `count` pages from page `start`.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Extent {
    pub start: u32,
    pub count: u32,
}

impl Extent {
    /// The page of the memory that is page `index` of this run; `None` past its end.
    pub fn page(&self, index: u32) -> Option<u32> {
        (index < self.count).then(|| self.start + index)
    }
}

pub struct Pages {
    base: u32,
    total: u32,
    free: [Extent; EXTENTS],
    n: usize,
}

impl Pages {
    /// The range `[base, base + bytes)`, all free. `None` when it is not 4 KiB aligned, starts below the stock writes, ends above the
    /// DSP's alias, or has more pages than the wire tag addresses.
    pub fn new(base: u32, bytes: u32) -> Option<Self> {
        let end = base.checked_add(bytes)?;
        let page = PAGE_BYTES as u32;
        let aligned = base.is_multiple_of(page) && bytes.is_multiple_of(page);
        let total = bytes / page;
        if bytes == 0 || !aligned || base < STOCK_END || end > PHYS_END || total > MAX_PAGES {
            return None;
        }
        let mut free = [Extent::default(); EXTENTS];
        free[0] = Extent {
            start: 0,
            count: total,
        };
        Some(Pages {
            base,
            total,
            free,
            n: 1,
        })
    }

    pub fn total(&self) -> u32 {
        self.total
    }

    /// The DSP's normal-word address of the first byte of page `page`.
    pub fn address(&self, page: u32) -> u32 {
        NW32_BASE + ((self.base + page * PAGE_BYTES as u32 - PHYS) >> 2)
    }

    /// The first page of a run of `count` free pages, first fit.
    pub fn take(&mut self, count: u32) -> Option<u32> {
        let i = self.free[..self.n].iter().position(|e| e.count >= count)?;
        let start = self.free[i].start;
        self.free[i].start += count;
        self.free[i].count -= count;
        if self.free[i].count == 0 {
            self.free.copy_within(i + 1..self.n, i);
            self.n -= 1;
        }
        Some(start)
    }

    /// Put a taken run back, merged with the neighbours.
    pub fn put(&mut self, run: Extent) {
        let Extent { start, count } = run;
        if count == 0 {
            return;
        }
        let n = self.n;
        let i = self.free[..n]
            .iter()
            .take_while(|e| e.start < start)
            .count();
        let joins_before = i > 0 && self.free[i - 1].start + self.free[i - 1].count == start;
        let joins_after = i < n && start + count == self.free[i].start;
        match (joins_before, joins_after) {
            (true, true) => {
                self.free[i - 1].count += count + self.free[i].count;
                self.free.copy_within(i + 1..n, i);
                self.n -= 1;
            }
            (true, false) => self.free[i - 1].count += count,
            (false, true) => {
                self.free[i].start = start;
                self.free[i].count += count;
            }
            (false, false) => {
                self.free.copy_within(i..n, i + 1);
                self.free[i] = run;
                self.n += 1;
            }
        }
    }

    /// The longest run of pages that are free or in `also` (at most `HELD` taken runs).
    pub fn longest(&self, also: impl Iterator<Item = Extent>) -> u32 {
        let mut runs = [Extent::default(); EXTENTS + HELD];
        let mut n = 0;
        for run in self.free[..self.n].iter().copied().chain(also.take(HELD)) {
            // insertion sort by start
            let mut i = n;
            while i > 0 && runs[i - 1].start > run.start {
                runs[i] = runs[i - 1];
                i -= 1;
            }
            runs[i] = run;
            n += 1;
        }
        let (mut best, mut from, mut end) = (0, 0, 0);
        for (i, run) in runs[..n].iter().enumerate() {
            if i == 0 || run.start != end {
                from = run.start;
            }
            end = run.start + run.count;
            best = best.max(end - from);
        }
        best
    }
}

#[cfg(test)]
mod tests;
