//! A ready-state snapshot of the store that a ColdFire-only boot may restore.

use std::path::Path;

/// One entry of the snapshot store, as the engine uses it: whether it exists, what its bytes are, and marking it used when a load
/// restores it. The plumbing chooses the entry and owns the store; the engine never names a file.
pub(crate) trait BootCache {
    /// Where the entry lives, for the load report.
    fn path(&self) -> &Path;
    fn exists(&self) -> bool;
    /// Mark the entry used (its recency orders the store's eviction).
    fn used(&self);
    fn read(&self) -> std::io::Result<Vec<u8>>;
}
