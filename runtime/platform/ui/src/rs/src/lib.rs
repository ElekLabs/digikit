//! core/ui: the pool of module views of the image. The rules and owners are the crate `dkrt-ui-views`; this object holds what the image links by name:
//! - [`image`]: the one `ViewPool` and `ui_views_pool` to reach it from C.
//! - [`seams`]: the C ABI of `view_pool.h` over a pool (`ui_views_*`).
//! - [`text_page_seams`]: the C ABI of `text_page.h` (`ui_text_page_*`): the scroll position of a text page.
//! - [`fw_stack`]: the top of the firmware's view stack (`ui_fw_top_view`), by the walk the runtime shares (`dkrt-view-stack`).
//! - [`scope_info`]: the info table `ui_scope_info`, by which the shortcuts service asks which module page is on top.
//!
//! Rules: UI task only; no `core::fmt`; every `extern "C"` function takes and returns integers or pointers. Built with rustc_codegen_gcc for -mcpu=54418 (finding 26).
// a host build (`cargo check`) has std; the object is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

mod fw_stack;
mod image;
mod scope_info;
mod seams;
mod text_page_seams;

/// Nothing here panics (every index is a typed slot). If it did, the fault handler of the runtime must report it, and `core::intrinsics::abort` is not stable: a write to an odd address raises an address
/// error, which it does report with the stack (the return addresses lead to the panicking code).
#[cfg(target_arch = "m68k")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: the write never completes; the CPU takes the exception first.
    unsafe { core::ptr::write_volatile(1 as *mut u32, 0) };
    loop {}
}
