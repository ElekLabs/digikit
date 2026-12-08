//! The tail file of a long selection on the card (`dkrt_sdk::sel_tail` has the format): two slots in the store, `digikit/selection.0` and `.1`. This is the only code of the
//! selection that touches the store. A write replaces one slot through the store's own commit (a whole file or the old one, as for any upload); the head names the slot it wants.

use crate::storage::{lock, store, store_writer as sw};
use core::ptr::null_mut;
use dkrt_sdk::proto::{E_INUSE, E_NOSTORE};
use dkrt_sdk::{E_BUSY, E_CARD_RO, E_SEL_WRITE, OK};

const PATHS: [&[u8; 20]; 2] = [b"digikit/selection.0\0", b"digikit/selection.1\0"];

pub(crate) struct TailFile;

impl TailFile {
    /// Read the file of `slot` into `dst` (`cap` bytes) and return its length, or the store's code (`E_NOT_FOUND` for a missing file, `E_BUSY`, ...).
    pub(crate) unsafe fn read(slot: u32, dst: *mut u8, cap: usize) -> Result<usize, i32> {
        let n = store::read_file(PATHS[(slot & 1) as usize].as_ptr(), dst, cap as u32);
        if n < 0 {
            Err(n)
        } else {
            Ok(n as usize)
        }
    }

    /// Replace the file of `slot` with the `len` bytes at `bytes` (16-byte aligned): `OK`, `E_BUSY` when the store lock or the write session is taken, `E_CARD_RO` when the card is
    /// not ours to write, else `E_SEL_WRITE`. The file is in the table, whole, or the old one is.
    pub(crate) unsafe fn write(slot: u32, bytes: *mut u8, len: usize) -> i32 {
        if !lock::acquire() {
            return E_BUSY;
        }
        let r = Self::write_locked(slot, bytes, len);
        lock::unlock();
        r
    }

    unsafe fn write_locked(slot: u32, bytes: *mut u8, len: usize) -> i32 {
        let b = lock::sdk_bufs();
        let path = PATHS[(slot & 1) as usize];
        let mut free = 0;
        let r = sw::begin(&b, sw::CORE, 0, path.as_ptr(), path.len() - 1, len as u32, None, false, &mut free);
        if r != OK {
            return Self::refused(r);
        }
        let handle = sw::handle();
        let r = sw::write(&b, sw::CORE, 0, handle, 0, bytes, len as u32, false);
        if r != OK {
            sw::abort(sw::CORE, 0, handle);
            return Self::refused(r);
        }
        Self::refused(sw::close(&b, sw::CORE, 0, handle, null_mut()))
    }

    /// The code of a failed step as the selection reports it.
    fn refused(r: i32) -> i32 {
        if r == OK || r == E_BUSY {
            r
        } else if r == E_INUSE || r == E_NOSTORE {
            E_CARD_RO
        } else {
            E_SEL_WRITE
        }
    }
}
