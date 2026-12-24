//! [`Scan`]: what a scan of the module store shows, as the selection reads it.

/// The rows of one scan, in entry order.
pub trait Scan {
    /// The modules the scan holds, one per row.
    fn count(&self) -> usize;
    /// The module files the store holds, when that is known: more than [`Scan::count`] when the scan could not hold them all.
    fn total(&self) -> Option<usize>;
    /// The store path of row `i`, without a NUL.
    fn path(&self, i: usize) -> &[u8];
    /// 0 not loaded, 1 loaded, 2 still loading.
    fn loaded(&self, i: usize) -> u8;
}
