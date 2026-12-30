//! `DspColumn`: what the DSP loader keeps per record of the loader (`REC_MAX` of them) beside its state (`DspState`, `DKRT_DSP`): the byte offset and length of each record's range in the DSP
//! area, and the loads waiting behind the one in flight. It is the package's own (a service reads `DspState` and never this), so a change of the number of records changes this and not
//! the service ABI. Host tools read the ranges by the host directory id `HOST_DSP_RANGES` (`mod_off` then `mod_len`, `REC_MAX` words each).

use dkrt_abi::dsp::Pending;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::REC_MAX;

#[repr(C)]
pub struct DspColumn {
    /// Per module record: byte offset into the area and length of its range (len 0: none).
    pub mod_off: [u32; REC_MAX],
    pub mod_len: [u32; REC_MAX],
    /// The loads behind the one in flight, in the order they start (`DspState::nwait` of them).
    pub waiting: [Pending; REC_MAX],
    /// The records whose rows the last `quiesce` could not clear. Last: no host tool reads past the ranges.
    pub(super) uncleared: RecordMask,
}

/// The loader's column (`DspColumn`).
#[no_mangle]
pub static mut DKRT_DSP_RANGES: DspColumn = unsafe { core::mem::zeroed() };

/// The loader's column.
pub fn col() -> &'static mut DspColumn {
    unsafe { &mut *core::ptr::addr_of_mut!(DKRT_DSP_RANGES) }
}

impl DspColumn {
    /// Has a clear of the rows of `rec` begun and not finished?
    pub(crate) fn clear_unfinished(&self, rec: usize) -> bool {
        self.uncleared.contains(rec)
    }
}
