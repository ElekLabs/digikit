//! core/input: the key capture of the image. The rules and owners are the crate `dkrt-input-keys`; this object holds what the image links by name:
//! - [`image`]: the one `KeyCapture` (`key_capture_state`) and the one `KeySubscribers` (`key_slots`, the column of the platform table `key_subscribers`);
//! - [`seams`]: the C ABI over them, which `key-walk.s` and core/ui (through the info table) call;
//! - [`keys_info`]: the info table `input_keys_info`.
//!
//! Rules: UI task only; no `core::fmt`; every `extern "C"` function takes and returns integers or pointers. Built with rustc_codegen_gcc for -mcpu=54418 (finding 26).
#![deny(clippy::fn_to_numeric_cast_any)]
// a host build (`cargo check`) has std; the object is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

mod image;
mod keys_info;
mod seams;

/// Nothing here panics (every index is a typed slot). If it did, the fault handler of the runtime must report it, and `core::intrinsics::abort` is not stable: a write to an odd address raises an address
/// error, which it does report with the stack (the return addresses lead to the panicking code).
#[cfg(target_arch = "m68k")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: the write never completes; the CPU takes the exception first.
    unsafe { core::ptr::write_volatile(1 as *mut u32, 0) };
    loop {}
}
