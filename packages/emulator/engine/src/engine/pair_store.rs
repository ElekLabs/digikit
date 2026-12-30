//! The snapshot store the host keeps the ready pairs in: where its entries live, the version of what they hold and the bookkeeping that
//! bounds it. The engine names and fills the entries; the host decides what the store keeps.

use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

/// The held right to boot an entry: dropping it releases the claim; the boot reports its progress to it.
pub trait BootHold: Send {
    /// The boot advanced (called often; the holder decides how often to record it for the processes that wait).
    fn progress(&self);
}

/// What the claim of an entry's boot gave.
pub enum BootClaim {
    /// This process boots and publishes; the lock stays held until the value is dropped.
    Boot(Box<dyn BootHold>),
    /// The entry appeared while another process booted it: restore it. `waited` is how long this claim waited.
    Ready { waited: Duration },
    /// No lock (deadline passed, cancelled, or the store is unwritable): boot as without the lock.
    Unlocked { waited: Duration },
}

/// What the engine asks of the host's snapshot store.
pub trait PairStore: Send + Sync {
    /// The directory of the store's entries (a ready pair is a directory below it).
    fn root(&self) -> PathBuf;

    /// The version of what a stored snapshot holds on the host side. A bump leaves the stored pairs unreachable: it is part of every key.
    fn format(&self) -> u32;

    /// An entry was restored or published again now: its use orders the eviction.
    fn used(&self, entry: &Path);

    /// A new entry was published: delete the least recently used ones while the store is over its cap, never `keep`.
    fn evict_except(&self, keep: &Path);

    /// Claim the right to boot `entry`: one process boots an entry at a time, another waits for it and restores it. `fresh` (an
    /// explicit cold start, a card overlay or kept RAM to apply) claims nothing; `ready` tells whether the entry is published; `cancel`
    /// ends a wait early; `on_wait` is told how far the other process's boot has advanced (a count that grows while it does) on each
    /// look of a wait.
    fn claim_boot(
        &self,
        fresh: bool,
        entry: &Path,
        ready: &dyn Fn() -> bool,
        cancel: &AtomicBool,
        on_wait: &dyn Fn(u64),
    ) -> BootClaim;
}
