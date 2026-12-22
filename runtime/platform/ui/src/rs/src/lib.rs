//! core/ui: the pool of module views of the image. The rules and owners are the crate `dkrt-ui-views`; this object holds what the image links by name:
//! - [`image`]: the one `ViewPool` and `ui_views_pool` to reach it from C.
//! - [`seams`]: the C ABI of `view_pool.h` over a pool (`ui_views_*`).
//!
//! Rules: UI task only; no `core::fmt`; every `extern "C"` function takes and returns integers or pointers. Built with rustc_codegen_gcc for -mcpu=54418 (finding 26).
#![deny(clippy::fn_to_numeric_cast_any)]
// a host build (`cargo check`) has std; the object is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

mod image;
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
