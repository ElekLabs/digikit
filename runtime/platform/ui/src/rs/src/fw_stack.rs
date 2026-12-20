//! The top of the firmware's view stack, for the pool (`ui_view_fw.top_view`): the walk is `dkrt_view_stack::top_view`, which the runtime's debug read calls too; this is only how core/ui reads a word.

use core::ptr::read_volatile;
use dkrt_view_stack::{top_view, Words};

/// Words of the stack that core/ui walks in the UI task: a node and a view are firmware objects that are alive while the stack is walked, so a null or odd address is the only thing refused.
struct StackWords;

impl Words for StackWords {
    fn word(&self, address: u32) -> Option<u32> {
        if address == 0 || address & 3 != 0 {
            return None;
        }
        // SAFETY: the address is a link of the firmware's view list in the UI task, which is the only task that changes it.
        Some(unsafe { read_volatile(address as *const u32) })
    }
}

/// The view on top of the firmware's view stack as an opaque word (the view object), 0 when the stack is empty or cannot be read now.
///
/// # Safety
/// The UI task only.
#[no_mangle]
pub unsafe extern "C" fn ui_fw_top_view() -> u32 {
    let brain = dkfw::view::brain_instance() as usize as u32;
    top_view(brain, &StackWords)
        .ok()
        .flatten()
        .map_or(0, |top| top.view())
}
