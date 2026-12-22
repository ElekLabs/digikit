//! The C ABI of `text_page.h`: the same file on the device (crate `dkrt-ui`) and in the host test (`host/src/text_page_seams.rs`, through `#[path]`). Each takes the page that `ui_text_page_init`
//! made in the memory of the caller (the firmware heap); a null page does nothing.

use dkrt_ui_views::TextPage;

/// The page behind the pointer a C caller holds.
///
/// # Safety
/// `page` is null or a page made by `ui_text_page_init`, which only the UI task uses.
unsafe fn page<'a>(page: *mut u8) -> Option<&'a mut TextPage> {
    (page as *mut TextPage).as_mut()
}

#[no_mangle]
pub extern "C" fn ui_text_page_size() -> u32 {
    core::mem::size_of::<TextPage>() as u32
}

/// Makes the page in `p`.
///
/// # Safety
/// `p` is null or writable for `ui_text_page_size` bytes, aligned for a `TextPage`.
#[no_mangle]
pub unsafe extern "C" fn ui_text_page_init(p: *mut u8) {
    if !p.is_null() {
        (p as *mut TextPage).write(TextPage::new());
    }
}

/// # Safety
/// As [`page`].
#[no_mangle]
pub unsafe extern "C" fn ui_text_page_rows(p: *mut u8, count: u32, fit: u32) {
    if let Some(p) = page(p) {
        p.set_rows(count as usize, fit as usize);
    }
}

/// # Safety
/// As [`page`].
#[no_mangle]
pub unsafe extern "C" fn ui_text_page_to_top(p: *mut u8) {
    if let Some(p) = page(p) {
        p.to_top();
    }
}

/// # Safety
/// As [`page`].
#[no_mangle]
pub unsafe extern "C" fn ui_text_page_top(p: *const u8) -> u32 {
    page(p as *mut u8).map_or(0, |p| p.top() as u32)
}

/// # Safety
/// As [`page`].
#[no_mangle]
pub unsafe extern "C" fn ui_text_page_key(p: *mut u8, now: u32, key: u32, flags: u32) -> u32 {
    page(p).map_or(0, |p| p.key(now, key, flags) as u32)
}

/// # Safety
/// As [`page`].
#[no_mangle]
pub unsafe extern "C" fn ui_text_page_turn(p: *mut u8, now: u32, delta: i32, coarse: u32) -> u32 {
    page(p).map_or(0, |p| p.turn(now, delta, coarse != 0) as u32)
}
