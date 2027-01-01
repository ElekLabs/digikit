//! `Allocator`: 4 KiB pages of the DSP's DDR range for samples, first fit, with the identity of each file and a cache of released blocks
//! (docs/design/dn2-sample-pool.md section 1). A block holds one sample: `channels` planes of `plane_pages` pages each, the right plane right
//! after the left one. PCM never moves.
use dkrt_sdk::sample_tracks::{FileId, Handle};

/// Bytes of a page, and the PCM16 frames of one plane of it.
pub const PAGE_BYTES: usize = 4096;
pub const PAGE_FRAMES: u32 = 2048;
/// Blocks of the table.
pub const BLOCKS: usize = 64;
/// At most `BLOCKS` blocks leave `BLOCKS + 1` holes; one spare.
const EXTENTS: usize = BLOCKS + 2;
/// The page index of the wire tag has 20 bits.
const MAX_PAGES: u32 = 1 << 20;
/// The end of the last stock write seen (finding 106); a range starts at or above it.
const STOCK_END: u32 = 0x8053_1000;
/// DDR's physical range, and the DSP's normal-word alias of it (finding 99).
const PHYS: u32 = 0x8000_0000;
const PHYS_END: u32 = 0xa000_0000;
const NW32_BASE: u32 = 0x1000_0000;
/// Every stock native file is 48 kHz (finding 81).
const RATE: u32 = 48_000;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum State {
    #[default]
    Free,
    /// Pages reserved, being written.
    Loading,
    /// Referenced.
    Ready,
    /// Not referenced; the content is valid until an allocation needs the room.
    Cached,
}

#[derive(Clone, Copy)]
struct Block {
    state: State,
    first_page: u32,
    plane_pages: u32,
    channels: u32,
    frames: u32,
    refs: u32,
    token: u32,
    /// `Cached`: the clock value at release; the smallest is evicted first.
    age: u32,
    /// The file, when its hash is known: the block may be shared.
    id: Option<(u32, u32, [u8; 32])>,
}

const FREE_BLOCK: Block = Block {
    state: State::Free,
    first_page: 0,
    plane_pages: 0,
    channels: 0,
    frames: 0,
    refs: 0,
    token: 0,
    age: 0,
    id: None,
};

#[derive(Clone, Copy, Default)]
struct Extent {
    start: u32,
    count: u32,
}

/// Where a block's pages are, for the transfer that writes them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layout {
    pub first_page: u32,
    pub plane_pages: u32,
    pub channels: u32,
    pub frames: u32,
}

/// Why no block was reserved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Full {
    /// No contiguous run of pages or no table entry, after evicting every cached block.
    Space,
    /// The token counter is exhausted: it never wraps.
    Tokens,
}

pub struct Allocator {
    base: u32,
    pages: u32,
    extents: [Extent; EXTENTS],
    n_extents: usize,
    blocks: [Block; BLOCKS],
    clock: u32,
    tokens: u32,
}

impl Allocator {
    /// An allocator with no range: every call refuses until `init`.
    pub const fn empty() -> Self {
        Allocator {
            base: 0,
            pages: 0,
            extents: [Extent { start: 0, count: 0 }; EXTENTS],
            n_extents: 0,
            blocks: [FREE_BLOCK; BLOCKS],
            clock: 0,
            tokens: 0,
        }
    }

    /// Take the range `[base, base + bytes)`. `false` (nothing changes) when it is not 4 KiB aligned, starts below the stock writes, ends
    /// above the DSP's alias, or has more pages than the wire tag addresses.
    pub fn init(&mut self, base: u32, bytes: u32) -> bool {
        let Some(end) = base.checked_add(bytes) else {
            return false;
        };
        let page = PAGE_BYTES as u32;
        let aligned = base.is_multiple_of(page) && bytes.is_multiple_of(page);
        if bytes == 0 || !aligned || base < STOCK_END || end > PHYS_END {
            return false;
        }
        let pages = bytes / PAGE_BYTES as u32;
        if pages > MAX_PAGES {
            return false;
        }
        *self = Self::empty();
        self.base = base;
        self.pages = pages;
        self.extents[0] = Extent {
            start: 0,
            count: pages,
        };
        self.n_extents = 1;
        true
    }

    /// An equal file that is ready or cached, shared: a ready block gains a reference and keeps its token; a cached one starts a new life
    /// with a new token.
    pub fn share(&mut self, id: &FileId, hash: bool) -> Option<usize> {
        if !hash {
            return None;
        }
        let key = (id.size, id.hash_kind, id.hash);
        let i = self
            .blocks
            .iter()
            .position(|b| matches!(b.state, State::Ready | State::Cached) && b.id == Some(key))?;
        let b = &mut self.blocks[i];
        if b.state == State::Ready {
            b.refs += 1;
        } else {
            b.token = self.tokens.checked_add(1)?;
            self.tokens = b.token;
            b.state = State::Ready;
            b.refs = 1;
        }
        Some(i)
    }

    /// Reserve a loading block for `frames` frames of `channels` planes, evicting cached blocks (oldest first) until it fits.
    pub fn reserve(
        &mut self,
        frames: u32,
        channels: u32,
        id: &FileId,
        hash: bool,
    ) -> Result<usize, Full> {
        let plane = frames.div_ceil(PAGE_FRAMES);
        if !(1..=2).contains(&channels) || frames == 0 || plane > self.pages / channels {
            return Err(Full::Space);
        }
        let need = plane * channels;
        let token = self.tokens.checked_add(1).ok_or(Full::Tokens)?;
        let page = loop {
            if let Some(page) = self.take_pages(need) {
                break page;
            }
            if !self.evict_oldest() {
                return Err(Full::Space);
            }
        };
        let entry = loop {
            if let Some(entry) = self.blocks.iter().position(|b| b.state == State::Free) {
                break entry;
            }
            if !self.evict_oldest() {
                self.free_pages(page, need);
                return Err(Full::Space);
            }
        };
        self.tokens = token;
        self.blocks[entry] = Block {
            state: State::Loading,
            first_page: page,
            plane_pages: plane,
            channels,
            frames,
            refs: 1,
            token,
            age: 0,
            id: hash.then_some((id.size, id.hash_kind, id.hash)),
        };
        Ok(entry)
    }

    /// The pages of `block` are written.
    pub fn publish(&mut self, block: usize) {
        if self.blocks[block].state == State::Loading {
            self.blocks[block].state = State::Ready;
        }
    }

    /// The load failed or was cancelled: the block and its pages go (nothing reads an unpublished block).
    pub fn abort(&mut self, block: usize) {
        if self.blocks[block].state == State::Loading {
            self.drop_block(block);
        }
    }

    /// Is `(block, token)` the current handle of a ready block?
    pub fn current(&self, block: u32, token: u32) -> bool {
        self.blocks
            .get(block as usize)
            .is_some_and(|b| b.state == State::Ready && b.token == token)
    }

    /// Give a reference back; at zero the block stays as cached. A stale handle is ignored.
    pub fn release(&mut self, block: u32, token: u32) {
        if !self.current(block, token) {
            return;
        }
        let b = &mut self.blocks[block as usize];
        if b.refs > 1 {
            b.refs -= 1;
            return;
        }
        self.clock += 1;
        b.refs = 0;
        b.state = State::Cached;
        b.age = self.clock;
    }

    /// Mono frames of the largest contiguous run of free and cached pages: a stereo sample needs one run for both planes.
    pub fn free_frames(&self) -> u32 {
        let mut runs = [Extent::default(); EXTENTS + BLOCKS];
        let mut n = 0;
        let cached = self.blocks.iter().filter(|b| b.state == State::Cached);
        for run in self.extents[..self.n_extents]
            .iter()
            .copied()
            .chain(cached.map(|b| Extent {
                start: b.first_page,
                count: b.channels * b.plane_pages,
            }))
        {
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
        best * PAGE_FRAMES
    }

    /// Where the pages of `block` go.
    pub fn layout(&self, block: usize) -> Layout {
        let b = &self.blocks[block];
        Layout {
            first_page: b.first_page,
            plane_pages: b.plane_pages,
            channels: b.channels,
            frames: b.frames,
        }
    }

    /// The handle words of `block` (the id is the table index).
    pub fn handle(&self, block: usize) -> Handle {
        let b = &self.blocks[block];
        let left = self.base + b.first_page * PAGE_BYTES as u32;
        let right = if b.channels == 2 {
            left + b.plane_pages * PAGE_BYTES as u32
        } else {
            left
        };
        Handle {
            id: block as u32,
            token: b.token,
            base_l: nw32(left),
            base_r: nw32(right),
            frames: b.frames,
            rate: RATE,
            channels: b.channels,
        }
    }

    fn drop_block(&mut self, block: usize) {
        let b = self.blocks[block];
        self.free_pages(b.first_page, b.channels * b.plane_pages);
        self.blocks[block] = FREE_BLOCK;
    }

    fn evict_oldest(&mut self) -> bool {
        let oldest = (0..BLOCKS)
            .filter(|&i| self.blocks[i].state == State::Cached)
            .min_by_key(|&i| self.blocks[i].age);
        oldest.map(|i| self.drop_block(i)).is_some()
    }

    /// The first page of a run of `count` free pages, first fit.
    fn take_pages(&mut self, count: u32) -> Option<u32> {
        let i = self.extents[..self.n_extents]
            .iter()
            .position(|e| e.count >= count)?;
        let start = self.extents[i].start;
        self.extents[i].start += count;
        self.extents[i].count -= count;
        if self.extents[i].count == 0 {
            self.extents.copy_within(i + 1..self.n_extents, i);
            self.n_extents -= 1;
        }
        Some(start)
    }

    /// Put `count` pages from `start` back, merged with the neighbours.
    fn free_pages(&mut self, start: u32, count: u32) {
        if count == 0 {
            return;
        }
        let n = self.n_extents;
        let i = self.extents[..n]
            .iter()
            .take_while(|e| e.start < start)
            .count();
        let joins_before = i > 0 && self.extents[i - 1].start + self.extents[i - 1].count == start;
        let joins_after = i < n && start + count == self.extents[i].start;
        match (joins_before, joins_after) {
            (true, true) => {
                self.extents[i - 1].count += count + self.extents[i].count;
                self.extents.copy_within(i + 1..n, i);
                self.n_extents -= 1;
            }
            (true, false) => self.extents[i - 1].count += count,
            (false, true) => {
                self.extents[i].start = start;
                self.extents[i].count += count;
            }
            (false, false) => {
                self.extents.copy_within(i..n, i + 1);
                self.extents[i] = Extent { start, count };
                self.n_extents += 1;
            }
        }
    }
}

/// The DSP's normal-word address of a physical DDR byte address of the range.
fn nw32(phys: u32) -> u32 {
    NW32_BASE + ((phys - PHYS) >> 2)
}

#[cfg(test)]
mod tests;
