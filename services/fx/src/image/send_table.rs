//! The send cells of the bound table: how many this image has. Nothing here keeps state; the send owner and the route list read it.
use super::facts::device_facts;
use super::info;
use super::send_layout::{w, AMOUNTS, SEND_MAX};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;

/// `inf` (a bound table of the effect pages, or null) when this device has send cells (at least one), else null.
unsafe fn with_cells(inf: *const u32) -> *const u32 {
    if inf.is_null() || iw(inf, w::CELLS) == 0 {
        return core::ptr::null();
    }
    inf
}

/// The info table when this image has send cells, else null.
pub(crate) unsafe fn send_info<C: CoreApi>(core: &C) -> *const u32 {
    with_cells(info(core))
}

/// The cells of the send page this image has (the CAPACITY limit of `SEND_SLOTS`): 0 without effect pages in this image or on a device with no send page.
pub unsafe fn slots<C: CoreApi>(core: &C) -> u32 {
    cells(send_info(core))
}

unsafe fn cells(inf: *const u32) -> u32 {
    if inf.is_null() {
        return 0;
    }
    iw(inf, w::CELLS).min(SEND_MAX as u32)
}

/// The tracks of this device, from its facts (`[digikit] tracks` of the device file), at most the amounts a send holds; 0 for a device that has no effect pages.
pub(crate) fn tracks<C: CoreApi>(core: &C) -> usize {
    device_facts(core.device_id()).map_or(0, |f| (f.tracks as usize).min(AMOUNTS))
}
