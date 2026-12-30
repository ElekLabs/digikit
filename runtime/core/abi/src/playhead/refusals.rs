//! Which refusals of the playhead were reported already: a page asks for a position at every redraw, so a missing source must be said once, not at every redraw.
use super::Error;

/// One flag for each cause (`Error::cause`). Asking again for a cause that was reported answers false until `reset`.
#[derive(Clone, Copy, Default, Debug)]
pub struct Refusals {
    seen: u8,
}

impl Refusals {
    pub const fn new() -> Self {
        Refusals { seen: 0 }
    }

    /// Whether `error` is the first of its cause. The cause counts as reported from now on.
    pub fn first(&mut self, error: Error) -> bool {
        let bit = 1 << error.cause();
        let first = self.seen & bit == 0;
        self.seen |= bit;
        first
    }

    /// The situation changed (the selection did): every cause is news again.
    pub fn reset(&mut self) {
        self.seen = 0;
    }
}
