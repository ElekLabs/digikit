/// Where one row is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowState {
    /// Unused, vacant.
    Free,
    /// Filled for a consumer.
    Leased,
    /// Filled by the holder with no consumer: a number kept for an absent module.
    Held,
    /// Vacated; reusable when idle for every reader class.
    Retiring,
    /// Not idle within the bound: never used again.
    Stuck,
}

/// One row: its state, the consumer (package id plus one; 0 none), the package that left it and may still be read through it (same coding), the sweeps spent waiting, the key.
#[derive(Clone, Copy)]
pub(crate) struct Row {
    pub(crate) state: RowState,
    pub(crate) consumer: u8,
    pub(crate) leaving: u8,
    pub(crate) polls: u16,
    pub(crate) key: u32,
}

impl Row {
    pub(crate) const FREE: Row = Row {
        state: RowState::Free,
        consumer: 0,
        leaving: 0,
        polls: 0,
        key: 0,
    };

    /// Whether the row is waiting for readers: vacated, or parked or taken over with a package still named.
    pub(crate) fn waiting(&self) -> bool {
        self.state == RowState::Retiring || self.leaving != 0
    }

    /// Whether the row waited the whole bound.
    pub(crate) fn stuck(&self) -> bool {
        self.state == RowState::Stuck || (self.leaving != 0 && self.polls >= crate::STUCK_POLLS)
    }
}
