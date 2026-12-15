//! The named counters of the capture.

use crate::count::Count;

/// The counters, in the order the info table publishes them (`input_keys_info`, `counters`): one 32-bit word each.
#[repr(C)]
pub struct Counters {
    /// Events the hook skipped (a nonzero interrupt mask). The hook's assembly adds to this first word; it must stay 0.
    pub(crate) masked: Count,
    /// Events with a key index of [`crate::KEYS`] or more: passed untracked.
    pub(crate) range: Count,
    /// Events consumed because their receiver went away.
    pub(crate) orphan: Count,
    /// Events delivered to a module view.
    pub(crate) routed: Count,
    pub(crate) claimed_subscriber: Count,
    pub(crate) claimed_view: Count,
    /// New downs that found an entry left over from an up that never came (a skipped up): the entry was replaced.
    pub(crate) stale: Count,
}

impl Counters {
    /// How many counters, the length of the published table.
    pub const WORDS: usize = 7;

    pub const fn new() -> Self {
        Self {
            masked: Count::new(),
            range: Count::new(),
            orphan: Count::new(),
            routed: Count::new(),
            claimed_subscriber: Count::new(),
            claimed_view: Count::new(),
            stale: Count::new(),
        }
    }

    pub fn masked(&self) -> u32 {
        self.masked.get()
    }

    pub fn range(&self) -> u32 {
        self.range.get()
    }

    pub fn orphan(&self) -> u32 {
        self.orphan.get()
    }

    pub fn routed(&self) -> u32 {
        self.routed.get()
    }

    pub fn claimed_subscriber(&self) -> u32 {
        self.claimed_subscriber.get()
    }

    pub fn claimed_view(&self) -> u32 {
        self.claimed_view.get()
    }

    pub fn stale(&self) -> u32 {
        self.stale.get()
    }
}

impl Default for Counters {
    fn default() -> Self {
        Self::new()
    }
}

const _: () = assert!(core::mem::size_of::<Counters>() == Counters::WORDS * 4);
