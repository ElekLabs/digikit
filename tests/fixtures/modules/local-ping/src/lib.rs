//! The fixture of a service that provides an API of its own (`local_ping_value`) and the whole provider contract of RC3: an owner object with the lifecycle part (it counts
//! the consumers that attach and detach), the tick part (it counts the passes), the query part (it answers the counters and `Q_LIST`) and the state part (the `count` of
//! consumers that ever attached survives a reload of the service). Its record kind, hook and settings fields wait for header table v4 and the Settings part.
//!
//! The platform-table use of docs/plans/extensibility.md: `start_in` opens the table `ping_rows` when the image has one (a test-only RAM table; with none the service runs as
//! before), `attach` leases one row to the consumer under the consumer's id, and `Q_LIST` lists each attached consumer with the consumer the table records. The service never
//! vacates a row: the lifecycle does, when the consumer or the service stops. Its one resource, `pings`, is the number of consumers it keeps a row for (the manifest says 8).
#![no_std]

use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::provider::query_list::{
    ListItem, ListReply, ListRequest, LocalKind, Q_LIST, Q_OWN,
};
use dkrt_svc_rt::dkrt_abi::provider::{
    name_hash, Command, Consumer, ConsumerId, Provider, Query, State, Status, Ticker,
};
use dkrt_svc_rt::dkrt_sdk::{E_NOT_FOUND, E_RANGE, E_TOO_BIG};

/// The name of the test-only platform table the fixture opens: a 4-byte column (the consumer's id as a word) and a 2-byte column (the id twice).
pub const TABLE: &str = "ping_rows";
/// The bytes of one row of `TABLE`.
pub const ROW_BYTES: usize = 6;
/// The record kind of the items `Q_LIST` lists: one per attached consumer, local to this service.
pub const ITEM_KIND: LocalKind = 1;
/// The most consumers the service keeps a row for (the `pings` resource of the manifest).
pub const PINGS: usize = 8;

/// The operation of the query: the three counters as big-endian words. A service's own operations start at `Q_OWN` (1 to 0xff are the contract's, `Q_LIST`).
pub const OP_COUNTERS: u32 = Q_OWN + 1;
/// The reply of `OP_COUNTERS`: attaches, detaches, ticks.
pub const COUNTERS_LEN: usize = 12;

/// The operation of the query that answers `count` (the state the part carries) as one big-endian word.
pub const OP_COUNT: u32 = Q_OWN + 2;
/// The operation of the command part: one more consumer is counted, and the new count is the reply (one big-endian word).
pub const OP_ADVANCE: u32 = Q_OWN + 3;
/// The layout of the bytes the state part exports: the count as one big-endian word. The number is no small one so that a test tells a layout from a count.
pub const STATE_VERSION: u16 = 0x0107;

/// The owner object: what it saw since `start`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LocalPing {
    attached: u32,
    detached: u32,
    ticks: u32,
    /// The consumer attached last (its owner id), 0 before any.
    last: u8,
    /// The consumers that attached since the first copy of the service started: the state a reload carries.
    count: u32,
    /// The handle of `TABLE` (negative: the image has none).
    table: i32,
    /// The consumers that hold a row now: owner id and row number (0 id: unused).
    rows: [(u8, u32); PINGS],
}

impl LocalPing {
    pub fn attached(&self) -> u32 {
        self.attached
    }

    pub fn detached(&self) -> u32 {
        self.detached
    }

    pub fn ticks(&self) -> u32 {
        self.ticks
    }

    pub fn last_attached(&self) -> u8 {
        self.last
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// The row the consumer `id` holds, if any.
    pub fn row_of(&self, id: u8) -> Option<u32> {
        self.rows.iter().find(|r| r.0 == id).map(|r| r.1)
    }
}

impl<C: CoreApi> Provider<C> for LocalPing {
    fn start_in(core: &C, slot: &mut core::mem::MaybeUninit<LocalPing>) -> Result<(), Status> {
        slot.write(LocalPing {
            table: core.table(name_hash(TABLE)),
            ..LocalPing::default()
        });
        Ok(())
    }

    fn attach(&mut self, core: &C, consumer: &Consumer<'_>) -> Result<(), Status> {
        let id = consumer.id().get();
        let slot = self
            .rows
            .iter_mut()
            .find(|r| r.0 == 0)
            .ok_or(dkrt_svc_rt::dkrt_sdk::E_TABLE_FULL)?;
        // the row number, or 0 when the image has no table: the service still lists the consumer
        let mut at = 0;
        if self.table >= 0 {
            let mut row = [0u8; ROW_BYTES];
            row[..4].copy_from_slice(&(id as u32).to_be_bytes());
            row[4..].copy_from_slice(&[id, id]);
            let n = core.table_add(self.table as u32, id, id as u32, &row);
            if n < 0 {
                return Err(n);
            }
            at = n as u32;
        }
        *slot = (id, at);
        self.attached += 1;
        self.count += 1;
        self.last = id;
        Ok(())
    }

    fn detach(&mut self, _: &C, consumer: ConsumerId) {
        self.detached += 1;
        // the lifecycle vacates the consumer's row: the service only forgets it
        if let Some(r) = self.rows.iter_mut().find(|r| r.0 == consumer.get()) {
            *r = (0, 0);
        }
    }
}

impl<C: CoreApi> Ticker<C> for LocalPing {
    fn tick(&mut self, _: &C, _: u32) {
        self.ticks += 1;
    }
}

impl<C: CoreApi> State<C> for LocalPing {
    const VERSION: u16 = STATE_VERSION;
    const ACCEPTS_FROM: u16 = STATE_VERSION;

    fn export_max(&self, _: &C) -> usize {
        4
    }

    fn export(&mut self, _: &C, out: &mut [u8]) -> usize {
        let Some(room) = out.get_mut(..4) else {
            return 0;
        };
        room.copy_from_slice(&self.count.to_be_bytes());
        4
    }

    fn import(&mut self, _: &C, from: Option<&[u8]>) -> Result<(), Status> {
        self.count = match from {
            None => 0,
            Some(b) => u32::from_be_bytes(b.try_into().map_err(|_| E_RANGE)?),
        };
        Ok(())
    }
}

impl<C: CoreApi> Query<C> for LocalPing {
    fn query(&self, core: &C, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, Status> {
        if op == Q_LIST {
            let req = ListRequest::parse(req)?;
            let mut items = [ListItem {
                key: 0,
                kind: 0,
                consumer: 0,
                body: &[],
            }; PINGS];
            let mut n = 0;
            for &(id, at) in self.rows.iter().filter(|r| r.0 != 0) {
                // the consumer the table records for the row (the id itself when the image has no table)
                let consumer = if self.table >= 0 {
                    core.table_consumer(self.table as u32, at)
                } else {
                    id
                };
                items[n] = ListItem {
                    key: id as u32,
                    kind: ITEM_KIND,
                    consumer,
                    body: &[],
                };
                n += 1;
            }
            return ListReply::new(reply)?.fill(&req, items[..n].iter().copied());
        }
        if op == OP_COUNT {
            reply
                .get_mut(..4)
                .ok_or(E_TOO_BIG)?
                .copy_from_slice(&self.count.to_be_bytes());
            return Ok(4);
        }
        if op != OP_COUNTERS {
            return Err(E_NOT_FOUND);
        }
        let out = reply.get_mut(..COUNTERS_LEN).ok_or(E_TOO_BIG)?;
        for (word, value) in out
            .chunks_exact_mut(4)
            .zip([self.attached, self.detached, self.ticks])
        {
            word.copy_from_slice(&value.to_be_bytes());
        }
        Ok(COUNTERS_LEN)
    }
}

impl<C: CoreApi> Command<C> for LocalPing {
    fn command(&mut self, _core: &C, op: u32, _req: &[u8], reply: &mut [u8]) -> Result<usize, Status> {
        if op != OP_ADVANCE {
            return Err(E_NOT_FOUND);
        }
        // the room is checked first: a refusal leaves the count as it was
        let out = reply.get_mut(..4).ok_or(E_TOO_BIG)?;
        self.count += 1;
        out.copy_from_slice(&self.count.to_be_bytes());
        Ok(4)
    }
}

#[no_mangle]
pub extern "C" fn local_ping_value() -> u32 {
    42
}

dkrt_svc_rt::service!(
    LocalPing,
    "local-ping",
    &[],
    parts = [Tick, Query, Command, State],
    hooks = [],
    fills = [],
    exports = [("local_ping_value", local_ping_value)]
);
