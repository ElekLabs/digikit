//! The device under the owner: volatile access, the handler's address, the vector table of the port file and memory of the firmware.
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::Ordering::Relaxed;

use dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_sampler::pit::Regs;
use dkrt_svc_sampler::{Capture, Chip};

use crate::hooks::CAPTURE;

#[derive(Default)]
pub struct Volatile;

macro_rules! access {
    ($read:ident, $write:ident, $word:ty) => {
        fn $read(&self, at: u32) -> $word {
            // SAFETY: the owner names registers, the vector table and RAM only
            unsafe { read_volatile(DevAddr::new(at).ptr::<$word>()) }
        }
        fn $write(&self, at: u32, value: $word) {
            // SAFETY: as for the read
            unsafe { write_volatile(DevAddr::new(at).ptr::<$word>(), value) }
        }
    };
}

impl Regs for Volatile {
    access!(read8, write8, u8);
    access!(read16, write16, u16);
    access!(read32, write32, u32);
}

#[cfg(target_arch = "m68k")]
mod sys {
    extern "C" {
        /// The firmware's vector table, by the port file: the value is the address of the symbol.
        pub static sampler_vectors: u8;
        pub fn dk_fw_alloc(size: u32) -> *mut u8;
        pub fn dk_fw_free(block: *mut u8);
    }
}

/// A host build has no device: its tests drive the owner over a fake chip and never reach these.
#[cfg(not(target_arch = "m68k"))]
mod sys {
    #[allow(non_upper_case_globals)]
    pub static sampler_vectors: u8 = 0;
    pub unsafe fn dk_fw_alloc(_size: u32) -> *mut u8 {
        core::ptr::null_mut()
    }
    pub unsafe fn dk_fw_free(_block: *mut u8) {}
}

impl Chip for Volatile {
    fn vector_table(&self) -> u32 {
        DevAddr::of_static(core::ptr::addr_of!(sys::sampler_vectors)).get()
    }
    /// None until patchkit lets a service file declare its interrupt handler: the handler ends with `rte`, which it refuses in
    /// card code (packages/patchkit-build, `PRIVILEGED_OK`).
    fn handler(&self) -> Option<u32> {
        None
    }
    fn alloc(&self, bytes: u32) -> *mut u8 {
        // SAFETY: an import of the runtime
        unsafe { sys::dk_fw_alloc(bytes) }
    }
    unsafe fn free(&self, block: *mut u8) {
        // SAFETY: `block` is one of `alloc` (the caller's promise)
        unsafe { sys::dk_fw_free(block) }
    }
    fn publish(&self, capture: *const Capture) {
        CAPTURE.store(capture.cast_mut(), Relaxed);
    }
}
