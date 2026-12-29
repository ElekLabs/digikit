//! The operations of the `Command` part and the bytes of their requests and replies, big endian.
use dkrt_abi::provider::query_list::Q_OWN;

use crate::bank::Counts;

/// Request: u16 samples a second. Reply: the state. Starts a run, or changes the rate of the one that runs.
pub const OP_START: u32 = Q_OWN;
/// Reply: the state.
pub const OP_STOP: u32 = Q_OWN + 1;
/// Reply: the state. Counts as a read: the run goes on.
pub const OP_STATE: u32 = Q_OWN + 2;
/// Request: u32 the newest window the reader has whole, u16 first row. A first row of 0 ends the running window when no newer one
/// is closed yet, so that a repeat of a request answers the same window. Reply: [`PAGE_HEADER`] bytes and rows of [`ROW`].
pub const OP_READ: u32 = Q_OWN + 3;

pub const VERSION: u8 = 1;
/// u8 version, u8 state, u16 rate, u32 the last closed window.
pub const STATE_LEN: usize = 8;
/// The state, then u32 taken, idle, handler, outside, dropped, u16 rows of the window, u16 first row of this page.
pub const PAGE_HEADER: usize = STATE_LEN + 24;
/// u32 address, u32 count.
pub const ROW: usize = 8;

/// Why the reply says what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    Off = 0,
    Running = 1,
    /// Off: nobody read for the lease.
    Lapsed = 2,
    /// Off: the timer or its vector was changed by somebody else.
    Lost = 3,
}

pub fn put_state(out: &mut [u8], status: Status, rate: u16, window: u32) -> usize {
    out[0] = VERSION;
    out[1] = status as u8;
    out[2..4].copy_from_slice(&rate.to_be_bytes());
    out[4..8].copy_from_slice(&window.to_be_bytes());
    STATE_LEN
}

pub fn put_page_header(out: &mut [u8], counts: Counts, rows: u16, first: u16) {
    let words = [
        counts.taken,
        counts.idle,
        counts.handler,
        counts.outside,
        counts.dropped,
    ];
    for (at, word) in words.into_iter().enumerate() {
        let at = STATE_LEN + at * 4;
        out[at..at + 4].copy_from_slice(&word.to_be_bytes());
    }
    out[28..30].copy_from_slice(&rows.to_be_bytes());
    out[30..32].copy_from_slice(&first.to_be_bytes());
}

pub fn put_row(out: &mut [u8], (addr, count): (u32, u32)) {
    out[..4].copy_from_slice(&addr.to_be_bytes());
    out[4..8].copy_from_slice(&count.to_be_bytes());
}
