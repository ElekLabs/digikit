//! When a page is drawn again for a job that was counted: once for each answer. A page is otherwise drawn on input or while a voice sounds. An error, a busy store and a job that
//! was replaced or released ask for nothing, and the next draw the page makes of its own shows them. A redraw needs another key than the one before it, so a page that asks for the
//! same window and the same overview is not drawn without end.
use super::peak_job::{Key, KEY0};

pub(super) struct Redraws {
    /// The last overview and the last window a redraw was asked for.
    asked: [Key; 2],
    /// No tick has taken the redraw yet.
    due: bool,
}

impl Redraws {
    pub(super) const fn new() -> Redraws {
        Redraws {
            asked: [KEY0; 2],
            due: false,
        }
    }

    /// The job of `key` was counted.
    pub(super) fn ask(&mut self, key: &Key) {
        let asked = &mut self.asked[usize::from(key.is_window())];
        self.due |= *asked != *key;
        *asked = *key;
    }

    pub(super) fn take(&mut self) -> bool {
        core::mem::take(&mut self.due)
    }
}
