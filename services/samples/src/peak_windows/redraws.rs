//! When a page is drawn again for a job that was counted. A page is otherwise drawn on input or while a voice sounds. An error, a busy store and a job that was replaced or
//! released ask for nothing, and the next draw the page makes of its own shows them. A redraw is asked once for each answer, so that a page that asks the same in each draw is
//! not drawn without end: a window asks when its key is not that of the last window that asked, an overview when it is the first one of its entry since it was loaded (the pool
//! table keeps that bit, `PoolTable::first_overview`; a store holds one overview, so a page that shows two is counted for ever).
use super::peak_job::{Key, KEY0};

pub(super) struct Redraws {
    /// The last window a redraw was asked for.
    window: Key,
    /// No tick has taken the redraw yet.
    due: bool,
}

impl Redraws {
    pub(super) const fn new() -> Redraws {
        Redraws {
            window: KEY0,
            due: false,
        }
    }

    /// The window of `key` was counted.
    pub(super) fn window(&mut self, key: &Key) {
        self.due |= self.window != *key;
        self.window = *key;
    }

    /// An overview was counted; `first`: the first one of its entry.
    pub(super) fn overview(&mut self, first: bool) {
        self.due |= first;
    }

    pub(super) fn take(&mut self) -> bool {
        core::mem::take(&mut self.due)
    }
}
