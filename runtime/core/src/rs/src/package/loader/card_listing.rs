//! One folder of the card as the runtime lists it for a search or a need check: the entries (at most `CAND_MAX`), whether the folder held more, and whether the store
//! was busy. The one rule for it: the listing asks for `CAND_MAX + 1` entries, so a folder past the limit is seen as such; a busy store or any other listing error
//! (no store) gives no entries, and `busy` tells the first apart. The listing is *complete* (the entries are the whole folder) only when the store answered with a
//! count within `CAND_MAX`; a folder that does not exist answers 0. The boot's provider search (`services/`, `ports/`) and the menu's scan both read through it.
use super::cards::Cards;
use dkrt_sdk::DkrtStoreEntry;

/// Most `.dks` files of the folder the search remembers. A folder with more `.dks` files sets `Found::truncated`; the files past the limit are not looked at. `truncated` is also
/// set when every provider slot (`PROVIDER_MAX`) is taken and a need is left unsearched, or the port file has no slot: `find_providers` logs it (`E_PLAN_FIT`).
pub(crate) const CAND_MAX: usize = 32;

/// The buffer a listing reads into: one entry more than it keeps, to see a longer folder.
pub(crate) type ListingBuf = [DkrtStoreEntry; CAND_MAX + 1];

/// What one listing found; the entries stay in the caller's buffer, the first `count()` of them.
pub(crate) struct CardListing {
    count: usize,
    truncated: bool,
    busy: bool,
    complete: bool,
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
            complete: (0..=CAND_MAX as i32).contains(&found),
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

    /// Whether the entries are the whole folder: the store answered with a count within `CAND_MAX`. A busy store or any other error is not.
    pub(crate) fn complete(&self) -> bool {
        self.complete
    }
}
