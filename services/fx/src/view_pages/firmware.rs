//! The firmware calls of a change of a view (ColdFire only).
use super::{Firmware, ViewCalls};
use crate::page_plan::EffectView;
use dkrt_abi::dev_addr::DevAddr;

impl ViewCalls for Firmware {
    fn alloc(&mut self, bytes: u32) -> u32 {
        // SAFETY: the firmware's operator new, from the UI task
        DevAddr::of_ptr(unsafe { dkfw::mem::new(bytes) }).get()
    }

    fn set_page(&mut self, kind: EffectView, view: u32, index: u32) {
        let view = view as usize as *mut u8;
        // SAFETY: `view` is the view of this kind (its vptr was compared), from the UI task
        unsafe {
            match kind {
                EffectView::Master => dkfw::page::master_set_page(view, index),
                EffectView::Key | EffectView::Send => dkfw::page::set_page(view, index),
            }
        }
    }

    fn invalidate(&mut self, view: u32) {
        // SAFETY: the firmware's `View::invalidate`, from the UI task
        unsafe { dkfw::view::invalidate(view as usize as *mut u8) }
    }
}
