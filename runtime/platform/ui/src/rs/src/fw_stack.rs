//! The top of the firmware's view stack, for the pool (`ui_view_fw.top_view`): the walk and the bounded word reader are `dkrt_view_stack`'s (`top_view`, `DdrWords`), which the runtime's debug read uses too; this
//! only gives the reader the device's DDR window.

use dkrt_view_stack::{top_view, DdrWords};

/// The view on top of the firmware's view stack as an opaque word (the view object), 0 when the stack is empty or cannot be read now. `ddr_base` and `ddr_bytes` are the device's cached DDR window
/// (`dkrt_dev`): a word outside it is never read.
///
/// # Safety
/// The UI task only; the window is mapped memory.
#[no_mangle]
pub unsafe extern "C" fn ui_fw_top_view(ddr_base: u32, ddr_bytes: u32) -> u32 {
    // ast-grep-ignore: no-raw-device-address -- the firmware's Brain object (a linked firmware function's result, a 32-bit address of the device): never a host pointer
    let brain = dkfw::view::brain_instance() as usize as u32;
    top_view(brain, &DdrWords::new(ddr_base, ddr_bytes))
        .ok()
        .flatten()
        .map_or(0, |top| top.view())
}
