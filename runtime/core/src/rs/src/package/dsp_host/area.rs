//! `DspColumn`: what the DSP loader keeps per record of the loader (`REC_MAX` of them) beside its state (`DspState`, `DKRT_DSP`): the byte offset and length of each record's range in the DSP
//! area, and the loads waiting behind the one in flight. It is the package's own (a service reads `DspState` and never this), so a change of the number of records changes this and not
//! the service ABI. Host tools read the ranges by the host directory id `HOST_DSP_RANGES` (`mod_off` then `mod_len`, `REC_MAX` words each).

use crate::package::dsp_host::{info, iw};
use dkrt_abi::dsp::Pending;
use dkrt_abi::dsp::{I_AREA, I_AREA_BYTES};
use dkrt_abi::REC_MAX;

#[repr(C)]
pub struct DspColumn {
    /// Per module record: byte offset into the area and length of its range (len 0: none).
    pub mod_off: [u32; REC_MAX],
    pub mod_len: [u32; REC_MAX],
    /// The loads behind the one in flight, in the order they start (`DspState::nwait` of them).
    pub waiting: [Pending; REC_MAX],
}

/// The loader's column (`DspColumn`).
#[no_mangle]
pub static mut DKRT_DSP_RANGES: DspColumn = unsafe { core::mem::zeroed() };

/// The loader's column.
pub fn col() -> &'static mut DspColumn {
    unsafe { &mut *core::ptr::addr_of_mut!(DKRT_DSP_RANGES) }
}

// ---- the area ----------------------------------------------------------------------------------------------------------

/// Bytes of the area (0: the image has no DSP loader, or the device has no DSP).
pub unsafe fn area_bytes() -> u32 {
    DspArea::new().bytes()
}

/// The range column over the DSP area of `core/dsp-link`: where each record's range lies (`first_fit`, `set`, `clear`) and what is left (`stats`).
pub struct DspArea;

impl DspArea {
    pub const fn new() -> DspArea {
        DspArea
    }

    /// Bytes of the area (0: the image has no DSP loader, or the device has no DSP).
    pub unsafe fn bytes(&self) -> u32 {
        if !crate::package::resident::platform::has_dsp() || info().is_null() {
            0
        } else {
            iw(I_AREA_BYTES)
        }
    }

    /// The first byte of the area: the slot block of core/dsp-link lies directly below it, in the byte addresses of window 0.
    pub unsafe fn base(&self) -> u32 {
        iw(I_AREA)
    }

    /// The byte address in the DSP area where the range of record `rec` starts (`set` has run for it).
    pub unsafe fn range_base(&self, rec: usize) -> u32 {
        self.base() + col().mod_off[rec]
    }

    /// Record `rec` holds the range `[off, off + len)` of the area.
    pub fn set(&self, rec: usize, off: u32, len: u32) {
        col().mod_off[rec] = off;
        col().mod_len[rec] = len;
    }

    /// Record `rec` holds no range.
    pub fn clear(&self, rec: usize) {
        self.set(rec, 0, 0);
    }

    /// Whether record `rec` holds a range.
    pub fn holds(&self, rec: usize) -> bool {
        col().mod_len[rec] != 0
    }

    /// First fit: the lowest offset whose byte address is `align`-aligned and whose `len` bytes touch no other range.
    pub unsafe fn first_fit(&self, len: u32, align: u32) -> Option<u32> {
        dkrt_sdk::capacity::first_fit(
            iw(I_AREA),
            iw(I_AREA_BYTES),
            &col().mod_off,
            &col().mod_len,
            len,
            align,
        )
    }

    /// Free bytes in the area and the largest free range, for `dkrt_status`.
    pub unsafe fn stats(&self) -> (u32, u32) {
        let total = self.bytes();
        if total == 0 {
            return (0, 0);
        }
        let mut used = 0;
        let mut i = 0;
        while i < dkrt_abi::REC_CEIL {
            used += col().mod_len[i];
            i += 1;
        }
        let mut largest = 0;
        let mut cursor = 0u32;
        loop {
            let mut next = total;
            i = 0;
            while i < dkrt_abi::REC_CEIL {
                if col().mod_len[i] != 0 && col().mod_off[i] >= cursor && col().mod_off[i] < next {
                    next = col().mod_off[i];
                }
                i += 1;
            }
            if next - cursor > largest {
                largest = next - cursor;
            }
            if next >= total {
                break;
            }
            let mut len = 0;
            i = 0;
            while i < dkrt_abi::REC_CEIL {
                if col().mod_len[i] != 0 && col().mod_off[i] == next {
                    len = col().mod_len[i];
                }
                i += 1;
            }
            cursor = next + len;
        }
        (total - used, largest)
    }
}
