//! One folder of the card as the runtime lists it for a search or a need check: the entries (at most `CAND_MAX`), whether the folder held more, and whether the store
//! was busy. The one rule for it: the listing asks for `CAND_MAX + 1` entries, so a folder past the limit is seen as such; a busy store or any other listing error
//! (no folder, no store) gives no entries; `busy` tells the first apart. The boot's provider search (`services/`, `ports/`) and the menu's scan both read through it.
use super::discover::{Cards, CAND_MAX};
use dkrt_sdk::DkrtStoreEntry;

/// The buffer a listing reads into: one entry more than it keeps, to see a longer folder.
pub(crate) type ListingBuf = [DkrtStoreEntry; CAND_MAX + 1];

/// What one listing found; the entries stay in the caller's buffer, the first `count()` of them.
pub(crate) struct CardListing {
    count: usize,
    truncated: bool,
    busy: bool,
}

impl CardListing {
    /// List the folder `prefix` (NUL-terminated) of `cards` into `buf`.
    pub(crate) unsafe fn read<C: Cards>(
        cards: &mut C,
        prefix: *const u8,
        buf: &mut ListingBuf,
    ) -> Self {
        let found = cards.list(prefix, buf.as_mut_ptr(), (CAND_MAX + 1) as u32);
        Self {
            count: if found <= 0 {
                0
            } else {
                (found as usize).min(CAND_MAX)
            },
            truncated: found > CAND_MAX as i32,
            busy: found == dkrt_sdk::E_BUSY,
        }
    }

    /// How many entries of the buffer are the folder's.
    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// The folder holds more files than `CAND_MAX`: the ones past the limit are not in the buffer.
    pub(crate) fn truncated(&self) -> bool {
        self.truncated
    }

    /// The store was busy: the folder may hold files that were not listed.
    pub(crate) fn busy(&self) -> bool {
        self.busy
    }

    /// Whether the entries are the whole folder: no truncation and no busy store.
    pub(crate) fn complete(&self) -> bool {
        !self.truncated && !self.busy
    }
}
