//! The seam to the registry of the module rows under DIGIKIT: what [`crate::RootList`] asks of it. The registry is the runtime's; the root keeps a row's key, never a module's function.

#[cfg(any(test, feature = "fake"))]
pub mod fake;

use crate::{root, RowText};
use dkrt_sdk::E_NOT_FOUND;

/// What names one row for as long as its module stays loaded: the hash of the module's path and a `generation` that each publish of a row has a new one of.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRowKey {
    path: u32,
    generation: u32,
}

impl MenuRowKey {
    pub const fn new(path: u32, generation: u32) -> Self {
        MenuRowKey { path, generation }
    }

    /// The same for a module that was loaded again.
    pub const fn path(self) -> u32 {
        self.path
    }
}

/// The rows of the loaded modules that have a page. On the UI task only.
pub trait MenuRows {
    /// The rows of live modules, at most [`root::MODULE_ROWS`].
    fn count(&self) -> usize;
    /// The `i`th row in load order, its text into `text` (cut to fit).
    fn row(&self, i: usize, text: &mut RowText<{ root::TEXT_BYTES }>) -> Option<MenuRowKey>;
    /// Opens the page of `key`'s module as that module. `OK`; `E_NOT_FOUND` when `key` matches no row (nothing ran); another code when the module refused.
    fn open(&self, key: MenuRowKey) -> i32;
    /// Moves when a row is published or withdrawn.
    fn revision(&self) -> u32;
}

/// The registry with no row.
pub struct NoMenuRows;

impl MenuRows for NoMenuRows {
    fn count(&self) -> usize {
        0
    }

    fn row(&self, _i: usize, _text: &mut RowText<{ root::TEXT_BYTES }>) -> Option<MenuRowKey> {
        None
    }

    fn open(&self, _key: MenuRowKey) -> i32 {
        E_NOT_FOUND
    }

    fn revision(&self) -> u32 {
        0
    }
}
