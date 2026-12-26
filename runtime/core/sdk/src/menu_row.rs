//! [`MenuRowDef`]: the `dk_menu_row_def` of `<dk/platform/menu_row.h>` for a service file written in Rust, which exports one as `dk_module_menu_row` for its row in the DIGIKIT menu.
use core::ffi::{c_void, CStr};

pub use crate::menu_row_consts::*;

/// What YES on the row runs, in the UI task.
pub type MenuRowOpenFn = unsafe extern "C" fn(*mut c_void);

/// The exported row. The C struct has the same layout; `patchkit pack` and the runtime read it by the offsets above.
#[repr(C)]
pub struct MenuRowDef {
    size: u32,
    open: MenuRowOpenFn,
    arg: *mut c_void,
    text: *const u8,
}

// SAFETY: a constant: the pointers are never written, and only the runtime reads them.
unsafe impl Sync for MenuRowDef {}

impl MenuRowDef {
    /// The row of a service file, which gives its own text (1 to 19 printable characters).
    pub const fn of_service(open: MenuRowOpenFn, text: &'static CStr) -> MenuRowDef {
        MenuRowDef {
            size: core::mem::size_of::<MenuRowDef>() as u32,
            open,
            arg: core::ptr::null_mut(),
            text: text.as_ptr().cast(),
        }
    }
}

// the layout is the header's on the device; a host's pointers are wider
#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(core::mem::size_of::<MenuRowDef>() == MENU_ROW_DEF_BYTES as usize);
    assert!(core::mem::offset_of!(MenuRowDef, open) == MENU_ROW_DEF_OPEN as usize);
    assert!(core::mem::offset_of!(MenuRowDef, arg) == MENU_ROW_DEF_ARG as usize);
    assert!(core::mem::offset_of!(MenuRowDef, text) == MENU_ROW_DEF_TEXT as usize);
};
