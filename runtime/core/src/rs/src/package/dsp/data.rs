//! A module's own DSP data, written from its ColdFire code (`dk_dsp_data_write`, `dk_dsp_data_busy`; device-test build).
//!
//! The words go into the zero-initialised data (bss) of the calling module's DSP object, which lies behind its image in the module's
//! range of the area: `reserve` notes where (`placed`). A write is copied into `BUF`, word by word in the DSP's byte order, and queued on the link as one bulk request of
//! the core, so the caller's memory is free at once and an unload needs no wait. One write at a time for all modules.
use super::{ds, range_base};
use crate::package::link::lk;
use core::ptr::addr_of_mut;
use dkrt_abi::dsp::PH_IDLE;
use dkrt_abi::link::{LinkResult, Owner, Stream, Ticket};
use dkrt_abi::REC_MAX;
use dkrt_sdk::*;

/// The most words of one write.
pub const DATA_WORDS: usize = 512;

struct Data {
    /// Byte offset of the bss in the module's range, and its bytes (0: the record has no DSP bss).
    off: [u32; REC_MAX],
    len: [u32; REC_MAX],
    buf: [u32; DATA_WORDS],
    ticket: Option<Ticket>,
    last: i32,
}

static mut DATA: Data = Data { off: [0; REC_MAX], len: [0; REC_MAX], buf: [0; DATA_WORDS], ticket: None, last: OK };

fn data() -> &'static mut Data {
    unsafe { &mut *addr_of_mut!(DATA) }
}

/// `reserve` placed the DSP object of record `rec`: its bss is `len` bytes, `off` bytes into its range.
pub(crate) fn placed(rec: usize, off: u32, len: u32) {
    let d = data();
    d.off[rec] = off;
    d.len[rec] = len & !3;
}

/// The range of record `rec` is given back.
pub(crate) fn dropped(rec: usize) {
    data().len[rec] = 0;
}

/// True while the write in flight is not settled; its result is kept for `dk_dsp_data_busy`.
unsafe fn pending() -> bool {
    let d = data();
    if let Some(t) = d.ticket {
        match lk().result(t) {
            LinkResult::Pending => return true,
            LinkResult::Done => d.last = OK,
            _ => d.last = E_DSP_XFER,
        }
        d.ticket = None;
    }
    false
}

/// The checks of a write by module source `src` (record + 1): the byte address in the area, or the status.
unsafe fn target(src: u8, offset: u32, words: *const u8, count: u32) -> Result<u32, i32> {
    if src == 0 || words.is_null() || count == 0 || count as usize > DATA_WORDS || offset & 3 != 0 {
        return Err(E_CONTRACT);
    }
    let rec = src as usize - 1;
    let d = data();
    if rec >= REC_MAX || ds().mod_len[rec] == 0 || d.len[rec] == 0 {
        return Err(E_NOT_FOUND);
    }
    if offset > d.len[rec] || count * 4 > d.len[rec] - offset {
        return Err(E_RANGE);
    }
    Ok(range_base(rec) + d.off[rec] + offset)
}

pub unsafe extern "C" fn dk_dsp_data_write(offset: u32, words: *const u8, count: u32) -> i32 {
    let dst = match target(crate::package::resident::dlog::current_source(), offset, words, count) {
        Ok(dst) => dst,
        Err(e) => return e,
    };
    // behind the loads: a module's image is sent before anything is written into its bss
    if ds().phase != PH_IDLE || ds().nwait != 0 || pending() {
        return E_BUSY;
    }
    let d = data();
    // the caller's words in the DSP's byte order (the link sends bytes; the DSP is little endian)
    let mut i = 0;
    while i < count as usize {
        d.buf[i] = core::ptr::read_unaligned(words.add(4 * i) as *const u32).to_le();
        i += 1;
    }
    match lk().submit(Owner::Core, &Stream::Bulk { dst, src: d.buf.as_ptr() as *const u8, len: count * 4 }) {
        Some(t) => {
            d.ticket = Some(t);
            OK
        }
        None => E_BUSY,
    }
}

pub unsafe extern "C" fn dk_dsp_data_busy() -> i32 {
    if pending() {
        1
    } else {
        data().last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_must_lie_in_the_callers_bss() {
        let _g = crate::test_lock::LOCK.lock_with_package().unwrap();
        unsafe {
            let w = [0u32; 4];
            let p = w.as_ptr() as *const u8;
            // outside module code, no words, too many, an odd offset
            assert_eq!(target(0, 0, p, 1), Err(E_CONTRACT));
            assert_eq!(target(1, 0, core::ptr::null(), 1), Err(E_CONTRACT));
            assert_eq!(target(1, 0, p, DATA_WORDS as u32 + 1), Err(E_CONTRACT));
            assert_eq!(target(1, 2, p, 1), Err(E_CONTRACT));
            // a record without a DSP part
            dropped(0);
            assert_eq!(target(1, 0, p, 1), Err(E_NOT_FOUND));
            // inside and outside the bss
            ds().mod_off[0] = 0x100;
            ds().mod_len[0] = 0x400;
            placed(0, 0x200, 64);
            assert_eq!(target(1, 64, p, 1), Err(E_RANGE));
            assert_eq!(target(1, 56, p, 3), Err(E_RANGE));
            assert_eq!(target(1, 68, p, 1), Err(E_RANGE));
            ds().mod_len[0] = 0;
            ds().mod_off[0] = 0;
            dropped(0);
        }
    }
}
