//! How many module files the store holds, past what a scan can hold. The resident core's list stops at `SCAN_MAX` entries of any file and says no total, so when it came back full the
//! folders under `modules/` are walked with the platform's directory listing, which has no cap. The listing reads the whole table again for each few entries of a folder (870 card reads
//! for 128 files, 160 000 for 2000), so the walk is taken a few reads at a time, from a UI poll.

use core::cell::Cell;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::storage::{DirEntry, EntryKind, ListStep, ROOT_STORE};

/// `DKM_UNKNOWN` of `dkm_scan.h`.
const UNKNOWN: u32 = u32::MAX;

/// The card reads of one step of the walk: each is a few sectors, so that a UI pass is held for some milliseconds only.
const READS: u32 = 4;

/// The number of module files the last scan found, and the walk that counts them when the list could not.
pub(super) struct ModuleTotal {
    total: Cell<u32>,
    /// The walk, its listing state and one directory entry: in the firmware heap, allocated once, when a list first comes back full.
    block: Cell<*mut u8>,
    counting: Cell<bool>,
}

/// Bytes of the walk in the block, rounded so that the listing state after it is 16-byte aligned.
const WALK_BYTES: usize = (core::mem::size_of::<Walk>() + 15) & !15;

impl ModuleTotal {
    pub(super) const fn new() -> ModuleTotal {
        ModuleTotal {
            total: Cell::new(UNKNOWN),
            block: Cell::new(core::ptr::null_mut()),
            counting: Cell::new(false),
        }
    }

    pub(super) fn get(&self) -> u32 {
        self.total.get()
    }

    pub(super) fn forget(&self) {
        self.total.set(UNKNOWN);
        self.counting.set(false);
    }

    /// The total of a scan: `listed` when its list held every file, else unknown until [`ModuleTotal::step`] has counted the folders. Starts that count again.
    pub(super) unsafe fn settle<P: PackagePlatform>(&self, platform: &P, listed: Option<u32>) {
        self.forget();
        if let Some(n) = listed {
            self.total.set(n);
            return;
        }
        if self.block.get().is_null() {
            let bytes = WALK_BYTES + Self::state_bytes(platform) + core::mem::size_of::<DirEntry>();
            let block = platform.alloc(bytes as u32);
            if block.is_null() {
                return;
            }
            block.cast::<Walk>().write(Walk::new());
            self.block.set(block);
        }
        (*self.block.get().cast::<Walk>()).start();
        self.counting.set(true);
    }

    fn state_bytes<P: PackagePlatform>(platform: &P) -> usize {
        (platform.list_state_bytes(ROOT_STORE) + 15) & !15
    }

    /// Takes the count on by a few card reads. True while there is more to count; after that [`ModuleTotal::get`] has the number, or unknown when a folder could not be read.
    pub(super) unsafe fn step<P: PackagePlatform>(&self, platform: &P) -> bool {
        if !self.counting.get() {
            return false;
        }
        let block = self.block.get();
        let state = block.add(WALK_BYTES);
        let step = (*block.cast::<Walk>()).step(
            &mut StoreFolders {
                platform,
                state,
                entry: state.add(Self::state_bytes(platform)).cast(),
            },
            READS,
        );
        if let Step::Done(n) = step {
            self.total.set(n);
        }
        self.counting.set(step == Step::More);
        self.counting.get()
    }
}

/// A path of the store that the scan can list: at most 63 bytes (the resident core's rule).
const PATH_MAX: usize = 63;
/// Folders that may wait to be listed; a store with more is not counted.
const PENDING: usize = 16;

/// The folders of the store, one open at a time.
pub(crate) trait Folders {
    /// Opens `dir` for [`Folders::next`]; false when it cannot be.
    fn open(&mut self, dir: &[u8]) -> bool;
    /// The next of the open folder.
    fn next(&mut self) -> Next<'_>;
}

/// What [`Folders::next`] gave.
pub(crate) enum Next<'a> {
    Entry {
        name: &'a [u8],
        folder: bool,
        size: u32,
    },
    /// A card read, with no entry yet.
    Read,
    End,
    /// The folder cannot be read now (an error, or a busy store).
    Failed,
}

/// What a [`Walk::step`] ended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    More,
    /// The `.dkm` files under `modules/`.
    Done(u32),
    Failed,
}

fn is_dkm_name(name: &[u8]) -> bool {
    name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(b".dkm")
}

/// The count of the `.dkm` files under `modules/` by the rule of the scan (a file with data whose path fits 63 bytes), as far as it has got.
pub(crate) struct Walk {
    pending: [[u8; PATH_MAX + 1]; PENDING],
    lens: [usize; PENDING],
    waiting: usize,
    /// The folder that is open (`open`).
    dir: [u8; PATH_MAX + 1],
    len: usize,
    open: bool,
    count: u32,
}

impl Walk {
    pub(crate) const fn new() -> Walk {
        Walk {
            pending: [[0; PATH_MAX + 1]; PENDING],
            lens: [0; PENDING],
            waiting: 0,
            dir: [0; PATH_MAX + 1],
            len: 0,
            open: false,
            count: 0,
        }
    }

    /// A count from the start.
    pub(crate) fn start(&mut self) {
        self.pending[0][..7].copy_from_slice(b"modules");
        self.lens[0] = 7;
        self.waiting = 1;
        self.open = false;
        self.count = 0;
    }

    /// Goes on until `reads` card reads were made or the count ended.
    pub(crate) fn step(&mut self, folders: &mut impl Folders, mut reads: u32) -> Step {
        loop {
            if !self.open {
                if self.waiting == 0 {
                    return Step::Done(self.count);
                }
                self.waiting -= 1;
                self.dir = self.pending[self.waiting];
                self.len = self.lens[self.waiting];
                if !folders.open(&self.dir[..self.len]) {
                    return Step::Failed;
                }
                self.open = true;
            }
            match folders.next() {
                Next::Entry { name, folder, size } => {
                    if !self.take(name, folder, size) {
                        return Step::Failed;
                    }
                }
                Next::Read => {
                    reads = reads.saturating_sub(1);
                    if reads == 0 {
                        return Step::More;
                    }
                }
                Next::End => self.open = false,
                Next::Failed => return Step::Failed,
            }
        }
    }

    /// One entry of the open folder: a module is counted, a folder waits its turn. False when more folders wait than are held.
    fn take(&mut self, name: &[u8], folder: bool, size: u32) -> bool {
        let n = self.len + 1 + name.len();
        if n > PATH_MAX {
            return true;
        }
        if !folder {
            self.count += u32::from(size != 0 && is_dkm_name(name));
            return true;
        }
        if self.waiting == PENDING {
            return false;
        }
        let to = &mut self.pending[self.waiting];
        to[..self.len].copy_from_slice(&self.dir[..self.len]);
        to[self.len] = b'/';
        to[self.len + 1..n].copy_from_slice(name);
        self.lens[self.waiting] = n;
        self.waiting += 1;
        true
    }
}

/// [`Folders`] over the platform's listing: `state` is a block of `list_state_bytes(ROOT_STORE)` bytes, `entry` one directory entry.
struct StoreFolders<'a, P: PackagePlatform> {
    platform: &'a P,
    state: *mut u8,
    entry: *mut DirEntry,
}

impl<P: PackagePlatform> Folders for StoreFolders<'_, P> {
    fn open(&mut self, dir: &[u8]) -> bool {
        // SAFETY: `state` is the block the caller allocated for this
        unsafe { self.platform.list_open(ROOT_STORE, dir, self.state).is_ok() }
    }

    fn next(&mut self) -> Next<'_> {
        // SAFETY: `state` and `entry` are the blocks the caller allocated for this
        unsafe {
            match self.platform.list_next(self.state, &mut *self.entry) {
                Ok(ListStep::Entry) => {
                    let e = &*self.entry;
                    Next::Entry {
                        name: e.name(),
                        folder: e.stat.kind == EntryKind::Dir,
                        size: e.stat.size,
                    }
                }
                Ok(ListStep::Pending) => Next::Read,
                Ok(ListStep::End) => Next::End,
                // a busy store is not asked again: the total stays unknown until the next scan
                Err(_) => Next::Failed,
            }
        }
    }
}

#[cfg(test)]
mod tests;
