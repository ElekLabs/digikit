//! The two head copies of the selection record on the card: one sector each, sequence number and CRC. This file reads them, chooses between them and writes one, the part
//! of the selection that survives a cut write (`first_write`: never the only valid copy first). What the record holds (paths, the tail) is `Record` and `selection::draft`.

use crate::block_write_with;
use crate::card;
use crate::platform::PLATFORM;
use dkrt_abi::platform::Platform;
use core::ptr::addr_of_mut;
use dkrt_sdk::sel::{self, Record};
use dkrt_sdk::*;

#[repr(C, align(16))]
pub struct Sector([u8; 512]);
#[no_mangle]
pub static mut DKRT_SECBUF: Sector = Sector([0; 512]);

fn secbuf() -> *mut u8 {
    unsafe { addr_of_mut!(DKRT_SECBUF) as *mut u8 }
}

/// One selection copy as read from the card.
#[derive(Clone, Copy)]
enum CopyRead {
    /// The read worked and the record is good.
    Valid(Record),
    /// The read worked and the record is bad.
    Invalid,
    /// The block read failed.
    ReadError,
}

/// The selection as the two copies give it.
#[derive(Clone, Copy)]
pub(crate) enum Choice {
    /// The valid copy with the higher sequence number (A when equal), the copy it is in, and whether the other copy is valid too.
    Use { record: Record, copy: u32, other_valid: bool },
    /// No valid copy and no read error: nothing was ever saved.
    Empty,
    /// No valid copy and at least one read error: the record cannot be known.
    Unreadable,
}

/// The choice from the two copies. A valid copy wins even when the other copy could not be read.
fn choose(a: CopyRead, b: CopyRead) -> Choice {
    match (a, b) {
        (CopyRead::Valid(x), CopyRead::Valid(y)) => {
            if y.seq > x.seq {
                Choice::Use { record: y, copy: 1, other_valid: true }
            } else {
                Choice::Use { record: x, copy: 0, other_valid: true }
            }
        }
        (CopyRead::Valid(x), _) => Choice::Use { record: x, copy: 0, other_valid: false },
        (_, CopyRead::Valid(y)) => Choice::Use { record: y, copy: 1, other_valid: false },
        (CopyRead::ReadError, _) | (_, CopyRead::ReadError) => Choice::Unreadable,
        _ => Choice::Empty,
    }
}

/// The copy `selection_set` writes first: the one that is not the only valid copy, so that a cut write leaves a valid copy.
pub(super) fn first_write(c: &Choice) -> u32 {
    match c {
        Choice::Use { copy: 0, other_valid: false, .. } => 1,
        _ => 0,
    }
}

/// Read one copy (0 = A, 1 = B).
unsafe fn read_copy<P: Platform>(p: &P, i: u32) -> CopyRead {
    let sector = if i == 0 { crate::store::layout().sel_a() } else { crate::store::layout().sel_b() };
    if p.block_read(sector, 512, secbuf()) != 0 {
        return CopyRead::ReadError;
    }
    parse_copy(&*(secbuf() as *const [u8; 512]))
}

/// A copy sector that was read: valid, or bad (magic, version, CRC or count).
fn parse_copy(b: &[u8; 512]) -> CopyRead {
    match sel::decode(b) {
        Some(r) => CopyRead::Valid(r),
        None => CopyRead::Invalid,
    }
}

/// The record in use, read from both copies.
pub(crate) unsafe fn current() -> Choice {
    current_with(&PLATFORM)
}

/// `current` over a platform (the host tests drive it with `FakePlatform`).
pub(crate) unsafe fn current_with<P: Platform>(p: &P) -> Choice {
    // the card's state first (reads only): a card too small has no store, which is an empty record and not a read failure
    card::check_with(p);
    current_on(card::state() == CARD_TOO_SMALL, |i| read_copy(p, i))
}

/// `current` with the card state and the copy reader given: no store means `Empty` with no read.
fn current_on(no_store: bool, mut read: impl FnMut(u32) -> CopyRead) -> Choice {
    if no_store {
        return Choice::Empty;
    }
    let a = read(0);
    let b = read(1);
    choose(a, b)
}

/// Write `r` to copy `i` (0 = A, 1 = B). Only these two sectors are ever written.
pub(super) unsafe fn write_copy<P: Platform>(p: &P, i: u32, r: &Record) -> i32 {
    let sector = if i == 0 { crate::store::layout().sel_a() } else { crate::store::layout().sel_b() };
    let b = &mut *(secbuf() as *mut [u8; 512]);
    sel::encode(r, b);
    let e = block_write_with(p, sector, 512, secbuf());
    if e == E_CARD_RO || e == E_RANGE {
        return e;
    }
    if e != 0 {
        return E_SEL_WRITE;
    }
    OK
}


#[cfg(test)]
mod tests;
