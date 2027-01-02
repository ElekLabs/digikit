//! `Catalogue`: which file lies in which region of the sound memory, and who uses it. An entry is what a handle names: its index is the
//! handle's id and its token is new each time the entry starts a life. A released entry keeps its region as a cache until the memory needs
//! the room.
use super::planes::Planes;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_sdk::sample_tracks::{FileId, Handle, ID_HASH_VALID};
use dkrt_sound_memory::{Region, REGIONS};

/// Entries of the catalogue: one for each region the memory can hold.
pub const ENTRIES: usize = REGIONS;
/// Every stock native file is 48 kHz (finding 81).
const RATE: u32 = 48_000;

/// The content of a file: two files with equal keys are one sample. A file without a hash has none and is never shared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    size: u32,
    hash_kind: u32,
    hash: [u8; 32],
}

impl Key {
    pub fn of(id: &FileId) -> Option<Key> {
        (id.flags & ID_HASH_VALID != 0 && id.hash_kind != 0).then_some(Key {
            size: id.size,
            hash_kind: id.hash_kind,
            hash: id.hash,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    Free,
    /// Its region is being filled.
    Loading,
    /// In use.
    Ready,
    /// Not in use; the region holds the sample until the room is needed.
    Cached,
}

#[derive(Clone, Copy)]
struct Entry {
    stage: Stage,
    region: Region,
    planes: Planes,
    key: Option<Key>,
    users: u32,
    token: u32,
    /// `Cached`: the clock value at release; the smallest goes first.
    age: u32,
}

pub struct Catalogue {
    entries: [Entry; ENTRIES],
    clock: u32,
    tokens: u32,
}

impl Catalogue {
    /// An empty catalogue, made where it lives: its entries are too large for a task's stack.
    pub fn init_in(out: &mut MaybeUninit<Self>) {
        let p = out.as_mut_ptr();
        // SAFETY: each field is written whole through its own pointer, each entry on its own
        unsafe {
            let entries = addr_of_mut!((*p).entries).cast::<Entry>();
            for i in 0..ENTRIES {
                entries.add(i).write(Entry {
                    stage: Stage::Free,
                    region: Region::default(),
                    planes: Planes::default(),
                    key: None,
                    users: 0,
                    token: 0,
                    age: 0,
                });
            }
            addr_of_mut!((*p).clock).write(0);
            addr_of_mut!((*p).tokens).write(0);
        }
    }

    /// As `init_in`, by value, for a test.
    #[cfg(test)]
    pub fn new() -> Self {
        let mut out = MaybeUninit::uninit();
        Self::init_in(&mut out);
        // SAFETY: made above
        unsafe { out.assume_init() }
    }

    /// The entry of an equal file that is ready or cached, with one more user: a ready one keeps its token, a cached one starts a new
    /// life with a new one.
    pub fn share(&mut self, key: Option<Key>) -> Option<usize> {
        key?;
        let i = self
            .entries
            .iter()
            .position(|e| matches!(e.stage, Stage::Ready | Stage::Cached) && e.key == key)?;
        if self.entries[i].stage == Stage::Ready {
            self.entries[i].users += 1;
        } else {
            let token = self.tokens.checked_add(1)?;
            self.tokens = token;
            let e = &mut self.entries[i];
            (e.stage, e.users, e.token) = (Stage::Ready, 1, token);
        }
        Some(i)
    }

    /// Can another entry be added: a token is left (the counter never wraps)?
    pub fn has_token(&self) -> bool {
        self.tokens != u32::MAX
    }

    /// Enter a sample that is loading into `region`; `None` when every entry is taken or no token is left.
    pub fn add(&mut self, region: Region, planes: Planes, key: Option<Key>) -> Option<usize> {
        let i = self.free_entry()?;
        let token = self.tokens.checked_add(1)?;
        self.tokens = token;
        self.entries[i] = Entry {
            stage: Stage::Loading,
            region,
            planes,
            key,
            users: 1,
            token,
            age: 0,
        };
        Some(i)
    }

    /// An entry that `add` can take.
    pub fn free_entry(&self) -> Option<usize> {
        self.entries.iter().position(|e| e.stage == Stage::Free)
    }

    /// The region of entry `i` is filled.
    pub fn publish(&mut self, i: usize) {
        if self.entries[i].stage == Stage::Loading {
            self.entries[i].stage = Stage::Ready;
        }
    }

    /// Forget entry `i`; its region is the caller's to release.
    pub fn remove(&mut self, i: usize) -> Region {
        self.entries[i].stage = Stage::Free;
        self.entries[i].region
    }

    /// Is `(i, token)` the current handle of a ready entry?
    pub fn current(&self, i: u32, token: u32) -> bool {
        self.entries
            .get(i as usize)
            .is_some_and(|e| e.stage == Stage::Ready && e.token == token)
    }

    /// One user less; with none the entry stays as cached. A stale handle is ignored.
    pub fn release(&mut self, i: u32, token: u32) {
        if !self.current(i, token) {
            return;
        }
        let e = &mut self.entries[i as usize];
        if e.users > 1 {
            e.users -= 1;
            return;
        }
        self.clock += 1;
        (e.users, e.stage, e.age) = (0, Stage::Cached, self.clock);
    }

    /// The cached entry that was released first.
    pub fn oldest_cached(&self) -> Option<usize> {
        (0..ENTRIES)
            .filter(|&i| self.entries[i].stage == Stage::Cached)
            .min_by_key(|&i| self.entries[i].age)
    }

    /// The regions of the cached entries, written to `out`.
    pub fn cached<'a>(&self, out: &'a mut [Region; ENTRIES]) -> &'a [Region] {
        let mut n = 0;
        for e in self.entries.iter().filter(|e| e.stage == Stage::Cached) {
            out[n] = e.region;
            n += 1;
        }
        &out[..n]
    }

    pub fn handle(&self, i: usize) -> Handle {
        let e = &self.entries[i];
        Handle {
            id: i as u32,
            token: e.token,
            base_l: e.region.address(0),
            base_r: e.region.address(e.planes.right()),
            frames: e.planes.frames,
            rate: RATE,
            channels: e.planes.channels,
        }
    }
}

#[cfg(test)]
mod tests;
