//! `SettleBacking`: the groups of a `SettleCtx` for a test. The runtime keeps them in a block of the arena for the length of `settle`; a test keeps them here, on its own memory.

use dkrt_abi::service::{SettleCtx, SettleList};
use dkrt_sdk::BOOT_ROWS;
use std::boxed::Box;

/// Room for the key groups of `BOOT_ROWS` modules.
pub struct SettleBacking {
    lists: Box<[[SettleList; SettleCtx::LISTS_MAX]; BOOT_ROWS]>,
}

impl SettleBacking {
    pub fn new() -> SettleBacking {
        SettleBacking {
            lists: Box::new([[SettleList::EMPTY; SettleCtx::LISTS_MAX]; BOOT_ROWS]),
        }
    }

    /// The groups, for a context that the caller builds over them (`HeaderTables::settle_ctx`).
    pub fn lists_ptr(&mut self) -> *mut [SettleList; SettleCtx::LISTS_MAX] {
        self.lists.as_mut_ptr()
    }

    /// An empty context over the backing; use it while the backing is alive and not moved.
    pub fn ctx(&mut self) -> SettleCtx {
        // SAFETY: the boxed array holds `BOOT_ROWS` entries and does not move while the backing lives.
        unsafe { SettleCtx::over(self.lists.as_mut_ptr(), BOOT_ROWS) }
    }
}

impl Default for SettleBacking {
    fn default() -> Self {
        Self::new()
    }
}
