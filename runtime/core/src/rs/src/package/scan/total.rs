//! How many module files the store holds, past what a scan can hold. The resident core's list stops at `SCAN_MAX` entries of any file and says no total, so when it came back full the
//! folders under `modules/` are walked with the platform's directory listing, which has no cap.

use core::cell::Cell;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::storage::{DirEntry, EntryKind, ListStep, ROOT_STORE};
use dkrt_sdk::E_BUSY;

/// `DKM_TOTAL_UNKNOWN` of `dkm_apply.h`.
const UNKNOWN: u32 = u32::MAX;

/// The number of module files the last scan found, and the block the walk lists with: in the firmware heap, allocated once, when a list first comes back full.
pub(super) struct ModuleTotal {
    total: Cell<u32>,
    walk: Cell<*mut u8>,
}

impl ModuleTotal {
    pub(super) const fn new() -> ModuleTotal {
        ModuleTotal {
            total: Cell::new(UNKNOWN),
            walk: Cell::new(core::ptr::null_mut()),
        }
    }

    pub(super) fn get(&self) -> u32 {
        self.total.get()
    }

    pub(super) fn forget(&self) {
        self.total.set(UNKNOWN);
    }

    /// The total of a scan: `listed` when its list held every file, else the folders are counted now; unknown when that fails.
    pub(super) unsafe fn settle<P: PackagePlatform>(&self, platform: &P, listed: Option<u32>) {
        let total = match listed {
            Some(n) => n,
            None => self.count(platform).unwrap_or(UNKNOWN),
        };
        self.total.set(total);
    }

    unsafe fn count<P: PackagePlatform>(&self, platform: &P) -> Option<u32> {
        let state = (platform.list_state_bytes(ROOT_STORE) + 15) & !15;
        if self.walk.get().is_null() {
            self.walk
                .set(platform.alloc((state + core::mem::size_of::<DirEntry>()) as u32));
        }
        let block = self.walk.get();
        if block.is_null() {
            return None;
        }
        count_modules(&mut StoreFolders {
            platform,
            state: block,
            entry: block.add(state) as *mut DirEntry,
        })
    }
}

/// A path of the store that the scan can list: at most 63 bytes (the resident core's rule).
const PATH_MAX: usize = 63;
/// Folders that may wait to be listed; a store with more is not counted.
const PENDING: usize = 16;
/// Steps of one folder's listing before it is given up: a step reads at most a few sectors, and a store holds far fewer entries.
const STEPS: u32 = 100_000;

/// The folders of the store.
pub(crate) trait Folders {
    /// Gives `each` the name, the folder flag and the size of every entry of `dir`. False when the folder could not be read whole.
    fn list(&mut self, dir: &[u8], each: &mut dyn FnMut(&[u8], bool, u32)) -> bool;
}

fn is_dkm_name(name: &[u8]) -> bool {
    name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(b".dkm")
}

/// The `.dkm` files under `modules/` by the rule of the scan (a file with data whose path fits 63 bytes), or none when a folder could not be read or more folders wait than are held.
pub(crate) fn count_modules(folders: &mut impl Folders) -> Option<u32> {
    let mut pending = [[0u8; PATH_MAX + 1]; PENDING];
    let mut lens = [0usize; PENDING];
    pending[0][..7].copy_from_slice(b"modules");
    lens[0] = 7;
    let (mut waiting, mut count, mut whole) = (1, 0, true);
    while waiting != 0 {
        waiting -= 1;
        let (dir, len) = (pending[waiting], lens[waiting]);
        let read = folders.list(&dir[..len], &mut |name, folder, size| {
            let n = len + 1 + name.len();
            if n > PATH_MAX {
                return;
            }
            if !folder {
                count += u32::from(size != 0 && is_dkm_name(name));
                return;
            }
            if waiting == PENDING {
                whole = false;
                return;
            }
            let to = &mut pending[waiting];
            to[..len].copy_from_slice(&dir[..len]);
            to[len] = b'/';
            to[len + 1..n].copy_from_slice(name);
            lens[waiting] = n;
            waiting += 1;
        });
        if !read || !whole {
            return None;
        }
    }
    Some(count)
}

/// [`Folders`] over the platform's listing: `state` is a block of `list_state_bytes(ROOT_STORE)` bytes, `entry` one directory entry.
struct StoreFolders<'a, P: PackagePlatform> {
    platform: &'a P,
    state: *mut u8,
    entry: *mut DirEntry,
}

impl<P: PackagePlatform> Folders for StoreFolders<'_, P> {
    fn list(&mut self, dir: &[u8], each: &mut dyn FnMut(&[u8], bool, u32)) -> bool {
        // SAFETY: `state` and `entry` are the blocks the caller allocated for this
        unsafe {
            if self
                .platform
                .list_open(ROOT_STORE, dir, self.state)
                .is_err()
            {
                return false;
            }
            for _ in 0..STEPS {
                match self.platform.list_next(self.state, &mut *self.entry) {
                    Ok(ListStep::Entry) => {
                        let e = &*self.entry;
                        each(e.name(), e.stat.kind == EntryKind::Dir, e.stat.size);
                    }
                    Ok(ListStep::Pending) => {}
                    Ok(ListStep::End) => return true,
                    // a busy store is asked again
                    Err(E_BUSY) => {}
                    Err(_) => return false,
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
