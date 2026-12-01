use super::ServiceTables;
use crate::{ReaderClock, RowWriter, TableHandle};

/// One `CoreApi::table*` call as the wire gives it: the verb and its arguments. [`ServiceTables::call`] runs it and answers the wire's `i32`, so the real core, the card imports
/// and the host fake share one conversion of results to statuses.
#[derive(Clone, Copy, Debug)]
pub enum TableCall<'a> {
    Open {
        name: u32,
    },
    Add {
        handle: u32,
        consumer: u8,
        key: u32,
        row: &'a [u8],
    },
    AddAt {
        handle: u32,
        at: u32,
        consumer: u8,
        key: u32,
        row: &'a [u8],
    },
    Hold {
        handle: u32,
        at: u32,
        key: u32,
        row: &'a [u8],
    },
    HoldFree {
        handle: u32,
        key: u32,
        row: &'a [u8],
    },
    Park {
        handle: u32,
        at: u32,
        row: &'a [u8],
    },
    Put {
        handle: u32,
        at: u32,
        column: u8,
        bytes: &'a [u8],
    },
    Release {
        handle: u32,
        at: u32,
    },
    Row {
        handle: u32,
        key: u32,
    },
    Consumer {
        handle: u32,
        at: u32,
    },
}

impl<W: RowWriter, K: ReaderClock> ServiceTables<'_, W, K> {
    /// Runs `c`: a handle, a row number, a consumer or 0 on success, a negative load status ([`TableError::status`](crate::TableError::status)) on refusal.
    pub fn call(&mut self, c: TableCall<'_>) -> i32 {
        let h = |w: u32| TableHandle::from_wire(w);
        let r = match c {
            TableCall::Open { name } => self.open(name).map(|h| h.to_wire() as i32),
            TableCall::Add {
                handle,
                consumer,
                key,
                row,
            } => self.add(h(handle), consumer, key, row).map(|n| n as i32),
            TableCall::AddAt {
                handle,
                at,
                consumer,
                key,
                row,
            } => self.add_at(h(handle), at, consumer, key, row).map(|()| 0),
            TableCall::Hold {
                handle,
                at,
                key,
                row,
            } => self.hold(h(handle), at, key, row).map(|()| 0),
            TableCall::HoldFree { handle, key, row } => {
                self.hold_free(h(handle), key, row).map(|n| n as i32)
            }
            TableCall::Park { handle, at, row } => self.park(h(handle), at, row).map(|()| 0),
            TableCall::Put {
                handle,
                at,
                column,
                bytes,
            } => self.put(h(handle), at, column, bytes).map(|()| 0),
            TableCall::Release { handle, at } => self.release(h(handle), at).map(|()| 0),
            TableCall::Row { handle, key } => self.row(h(handle), key).map(|n| n as i32),
            TableCall::Consumer { handle, at } => self.consumer(h(handle), at).map(i32::from),
        };
        r.unwrap_or_else(|e| e.status())
    }
}
