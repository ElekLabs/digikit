/// Where one row is in its life. Zero is `Free`, so a zeroed block is a block of free rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum RowState {
    /// Unused, vacant.
    Free = 0,
    /// Filled for a consumer.
    Leased,
    /// Filled by the service with no consumer: a number kept for an absent module, or a subscriber.
    Held,
    /// Vacated by `remove_owner`; free when the vacate is settled and the grace has gone by.
    Retiring,
    /// The vacate was not settled within the bound: never used again.
    Stuck,
}

/// One row's state, 12 bytes: the key, the UI pass of the vacate, the state, the service that wrote the row (package id plus one; 0 none), the consumer (same coding) and padding.
/// The blocks of rows are the image's reserve (`dk_table_desc.state`, 12 bytes for each row of the table), zeroed.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Row {
    key: u32,
    since: u16,
    state: RowState,
    owner: u8,
    consumer: u8,
    /// Explicit padding: the same 12 bytes where a `u32` aligns to 4 (host) and where it aligns to 2 (ColdFire).
    _reserved: [u8; 3],
}

/// Bytes of one [`Row`]: the size of the state block for each row of a table.
pub const ROW_BYTES: usize = 12;
const _: () = assert!(core::mem::size_of::<Row>() == ROW_BYTES);

impl Row {
    /// A free row: all zero.
    pub const FREE: Row = Row {
        key: 0,
        since: 0,
        state: RowState::Free,
        owner: 0,
        consumer: 0,
        _reserved: [0; 3],
    };

    pub(crate) fn state(&self) -> RowState {
        self.state
    }

    pub(crate) fn key(&self) -> u32 {
        self.key
    }

    pub(crate) fn owner(&self) -> u8 {
        self.owner
    }

    pub(crate) fn consumer(&self) -> u8 {
        self.consumer
    }

    pub(crate) fn since(&self) -> u16 {
        self.since
    }

    /// Whether the row is leased or held.
    pub(crate) fn live(&self) -> bool {
        matches!(self.state, RowState::Leased | RowState::Held)
    }

    pub(crate) fn leased(owner: u8, consumer: u8, key: u32) -> Row {
        Row {
            state: RowState::Leased,
            owner,
            consumer,
            key,
            ..Row::FREE
        }
    }

    pub(crate) fn held(owner: u8, key: u32) -> Row {
        Row {
            state: RowState::Held,
            owner,
            key,
            ..Row::FREE
        }
    }

    pub(crate) fn retiring(owner: u8, since: u16) -> Row {
        Row {
            state: RowState::Retiring,
            owner,
            since,
            ..Row::FREE
        }
    }

    pub(crate) fn stick(&mut self) {
        self.state = RowState::Stuck;
    }

    /// A held row: the consumer leaves, the row stays.
    pub(crate) fn park(&mut self) {
        self.state = RowState::Held;
        self.consumer = 0;
    }

    pub(crate) fn forget_owner(&mut self) {
        self.owner = 0;
    }
}
