//! The static of the image: the one ViewPool.

use dkrt_abi::ui_task::UiTask;
use dkrt_ui_views::ViewPool;

/// The one pool of the image. All zero is its initial state (.bss): no firmware table, every slot free. `ui_views_init` (from `module_views.c`, when the first view is opened) starts it.
static POOL: UiTask<ViewPool> = UiTask::new(ViewPool::new());

/// The pool as `ui_views *` for `module_views.c`.
#[no_mangle]
pub extern "C" fn ui_views_pool() -> *const ViewPool {
    POOL.get()
}
