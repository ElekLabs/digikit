//! The window onto fx's part of the project image: the bytes, and the one way to change them.

/// The image cannot take the bytes asked for; nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Full;

/// What `replace` lends: the new bytes to fill, and the part's bytes behind them (what the replacement did not take away), to read while the new bytes are written.
pub(crate) struct Window<'a> {
    pub(crate) new: &'a mut [u8],
    pub(crate) behind: &'a [u8],
}

/// fx's part of the live project image, as the project service lends it. The bytes are opaque to the service. fx keeps no copy: it reads and replaces its part through this window,
/// and keeps nothing of it between two calls (the address may change, and may be odd).
pub(crate) trait PartWindow {
    /// The part's bytes now (empty: the project holds none).
    fn bytes(&self) -> &[u8];
    /// Replace `remove` bytes at `at` by `insert` new bytes (the rest of the part moves) and hand out the new bytes to fill, with the bytes behind them. `Err(Full)`: the image cannot take it, the bytes are as they were. The slice has exactly `insert` bytes, and a replacement that does not grow the part (`insert <= remove`) is never refused.
    fn replace(&mut self, at: usize, remove: usize, insert: usize) -> Result<Window<'_>, Full>;
}
