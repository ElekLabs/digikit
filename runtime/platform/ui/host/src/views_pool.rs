//! The view pool for the C harness (tests/c/views.c): the real Rust owner (crate `dkrt-ui-views`), the one pool of the test binary, and the very file of seams that the device object compiles. Like the C statics
//! of the harness it is shared, so tests take `session()`; `ui_views_init` starts it again for each case.

use dkrt_abi::ui_task::UiTask;
use dkrt_ui_views::{SlotCookie, SlotIndex, ViewHandle, ViewPool};

// The C ABI of `view_pool.h`, as in the object of the image (the harness calls them by name).
#[path = "../../src/rs/src/seams.rs"]
mod seams;

static POOL: UiTask<ViewPool> = UiTask::new(ViewPool::new());

/// The pool as `ui_views *`.
#[no_mangle]
pub extern "C" fn dkui_views_pool() -> *const ViewPool {
    POOL.get()
}

/// The cookie that a view of `slot` has when it was opened with `handle` (0 for a slot that never opened one: count 0), or the slot number alone for a number outside the pool.
#[no_mangle]
pub extern "C" fn dkui_view_cookie(slot: u32, handle: usize) -> u32 {
    let handle = ViewHandle::from_raw(handle);
    SlotIndex::from_number(slot).map_or(slot, |slot| SlotCookie::new(slot, handle.count()).raw())
}
