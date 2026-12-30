//! [`Scan`]: what a scan of the module store shows, as the selection reads it.

/// The rows of one scan, in entry order.
pub trait Scan {
    /// The modules the scan holds, one per row.
    fn count(&self) -> usize;
    /// The store path of row `i`, without a NUL.
    fn path(&self, i: usize) -> &[u8];
    /// 0 not loaded, 1 loaded, 2 still loading.
    fn loaded(&self, i: usize) -> u8;
    /// Row `i` is loadable, but its needs could not be read: the fit rule does not count it.
    fn needs_unread(&self, i: usize) -> bool;
    /// The card may hold modules that the scan does not show.
    fn cut(&self) -> bool;
}
