//! What the interrupt's shim calls. The only state is the pointer to the capture of the run. The shim is not part of the file yet
//! (see `device.rs`); its source and test are in `tests/shim`.
use core::sync::atomic::{AtomicPtr, Ordering::Relaxed};

use dkrt_svc_sampler::pit::{Pit1, Regs};
use dkrt_svc_sampler::{Capture, Next};

use crate::device::Volatile;

#[cfg_attr(target_arch = "m68k", export_name = "dk_sampler_capture")]
pub static CAPTURE: AtomicPtr<Capture> = AtomicPtr::new(core::ptr::null_mut());

/// One sample, at interrupt level 6.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_sampler_sample(sr: u32, pc: u32) {
    // SAFETY: the owner publishes a capture before it opens the source and takes it away, masked, before it frees it
    let Some(capture) = (unsafe { CAPTURE.load(Relaxed).as_ref() }) else {
        return Pit1::stop(&Volatile);
    };
    match capture.take(pc, sr as u16, |at| Volatile.read16(at)) {
        Next::Modulus(modulus) => Pit1::next(&Volatile, modulus),
        Next::Stop => Pit1::stop(&Volatile),
    }
}
