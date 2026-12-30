use std::ffi::c_void;

/// The handle of `dk_ui_open`: only a token, as in core/ui.
pub(crate) static UI_TOKEN: u8 = 0;

/// # Safety
/// `out` is null or points at a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn dk_ui_open(ctx: *mut c_void, out: *mut *mut c_void) -> i32 {
    if ctx.is_null() || out.is_null() {
        return -48;
    }
    unsafe { *out = &UI_TOKEN as *const u8 as *mut c_void };
    0
}

/// core/ui's own handle, never one a module got: `dk_ui_core_handle` of src/owner_call.c compares with it.
static CORE_TOKEN: u8 = 0;

#[no_mangle]
pub extern "C" fn dk_ui_core_handle() -> *mut c_void {
    &CORE_TOKEN as *const u8 as *mut c_void
}
