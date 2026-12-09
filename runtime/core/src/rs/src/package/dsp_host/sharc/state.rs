//! The loader's state (`DspState`, `DKRT_DSP`) and its `retained` flag.

use core::ptr::addr_of_mut;
use dkrt_abi::dsp::*;

pub unsafe fn retained() -> bool {
    ds().phase == PH_RETAINED
}

#[repr(C)]
pub struct DlStatus {
    pub state: u32,
    pub err: u32,
    pub nchunks: u32,
    pub acked: u32,
    pub sent: u32,
    pub resent: u32,
    pub nerr: u32,
}
pub(crate) const DL_DONE: u32 = 2;
pub(crate) const DL_ERROR: u32 = 3;

/// The loader's state (`DspState`). The voice rows and the effect rows are the services' own (`DKRT_VROWS`, `DKRT_FROWS`).
#[no_mangle]
pub static mut DKRT_DSP: DspState = unsafe { core::mem::zeroed() };

pub fn ds() -> &'static mut DspState {
    unsafe { &mut *addr_of_mut!(DKRT_DSP) }
}

pub unsafe fn init_once() {
    let d = ds();
    if d.magic == STATE_MAGIC {
        return;
    }
    d.magic = STATE_MAGIC;
}
