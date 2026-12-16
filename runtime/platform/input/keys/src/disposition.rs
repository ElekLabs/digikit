//! What the walk does with an event.

/// The decision of the walk for one event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Disposition {
    /// No release callback and no view sees the event: the hook returns to the walker's caller.
    Consume,
    /// The stock walker runs.
    Pass,
}

impl Disposition {
    pub const fn is_consume(self) -> bool {
        matches!(self, Self::Consume)
    }
}
