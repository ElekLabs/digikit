//! The info table `ui_scope_info` (`[[info]]` of module.toml): how the shortcuts service asks which module page is on top. Words are pointer-sized link-time constants; a reader checks the magic and the version
//! before it calls.

use crate::image::ui_views_pool;
use crate::seams::ui_views_top_page;
use dkrt_ui_views::TopPage;

const MAGIC: usize = 0x5343_4f50; // 'SCOP'
const VERSION: usize = 1;

/// The words, in this order: magic, version, `top_page`.
#[repr(C)]
pub struct ScopeInfo {
    magic: usize,
    version: usize,
    /// Fills `*out` (a `ui_top_page` of `view_pool.h`) and returns 1 when a module page is on top, else returns 0 and writes nothing.
    top_page: unsafe extern "C" fn(*mut TopPage) -> i32,
}

// SAFETY: the table is constant: its words are numbers and the address of a function.
unsafe impl Sync for ScopeInfo {}

/// The page on top of the one pool of the image.
///
/// # Safety
/// The UI task only; `out` is writable.
unsafe extern "C" fn top_page(out: *mut TopPage) -> i32 {
    ui_views_top_page(ui_views_pool(), out)
}

#[no_mangle]
pub static ui_scope_info: ScopeInfo = ScopeInfo {
    magic: MAGIC,
    version: VERSION,
    top_page,
};
