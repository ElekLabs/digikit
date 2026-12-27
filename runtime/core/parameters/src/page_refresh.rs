//! The redraw a set value needs: the firmware's setter does not redraw an open page (finding 238 section 4).
use core::cell::Cell;

/// The screen the user looks at.
pub trait Screen {
    /// Draw the view on top again.
    fn redraw(&self);
}

/// One redraw per UI pass, however many values changed. UI task only.
pub struct PageRefresh {
    pending: Cell<bool>,
}

impl PageRefresh {
    pub const fn new() -> PageRefresh {
        PageRefresh {
            pending: Cell::new(false),
        }
    }

    /// A value changed.
    pub fn ask(&self) {
        self.pending.set(true);
    }

    /// Once per UI pass: redraw when a value changed since the last one.
    pub fn flush(&self, screen: &impl Screen) {
        if self.pending.replace(false) {
            screen.redraw();
        }
    }
}

impl Default for PageRefresh {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
