//! The effect pages state `FxpState` and its static `DKRT_FXP`.

use super::*;
use core::ptr::addr_of_mut;
use dkrt_abi::dsp::MAX_FX;

/// The effect pages' state: the strings the page rows point to. Who owns a page is `Effects`.
#[repr(C, align(4))]
pub struct FxpState {
    pub(crate) tab: [[u8; TEXT]; MAX_FX],
    pub(crate) title: [[u8; TEXT]; MAX_FX],
    pub(crate) rep_tab: [[u8; REP_SIZE]; MAX_FX],
    pub(crate) rep_title: [[u8; REP_SIZE]; MAX_FX],
}

#[no_mangle]
pub static mut DKRT_FXP: FxpState = unsafe { core::mem::zeroed() };

pub(crate) fn fs() -> &'static mut FxpState {
    unsafe { &mut *addr_of_mut!(DKRT_FXP) }
}
