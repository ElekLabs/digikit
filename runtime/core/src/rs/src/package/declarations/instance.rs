//! The device's one [`Declarations`] and the calls made on it: the loader's (`admit`, `would_admit`, `withdraw`, `counts`) and the core's (`entry`, behind `CoreApi::declared_*`
//! and `dkc_declared`). The methods say what each does.

use super::declarations::Declarations;
use crate::package::resident::state::on_other_task;
use core::cell::RefCell;
use core::ptr::NonNull;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::DeclaredCounts;
use dkrt_abi::image::Head;
use dkrt_abi::ui_task::UiTask;
use dkrt_sdk::E_CONTEXT;
use module_tables::Wanted;

/// All zero is empty, so it is `.bss`.
static DECLARATIONS: UiTask<RefCell<Declarations>> = UiTask::new(RefCell::new(Declarations::new()));

/// [`Declarations::admit`].
///
/// # Safety
/// As there.
pub(crate) unsafe fn admit<C: CoreApi>(
    core: &C,
    rec: usize,
    image: NonNull<u8>,
    base: u32,
    len: u32,
    exports: &[u8],
) -> Result<(), i32> {
    let mut held = DECLARATIONS.get().borrow_mut();
    held.admit(core, rec, image, base, len, exports)
}

/// [`Declarations::would_admit`].
///
/// # Safety
/// As there.
pub(crate) unsafe fn would_admit<C: CoreApi>(
    core: &C,
    rec: usize,
    file: *const u8,
    head: &Head,
    exports: &[u8],
) -> Result<(), i32> {
    Declarations::would_admit(core, rec, file, head, exports)
}

/// [`Declarations::withdraw`].
pub(crate) fn withdraw(rec: usize) {
    DECLARATIONS.get().borrow_mut().withdraw(rec)
}

/// [`Declarations::counts`].
pub(crate) fn counts(rec: usize) -> DeclaredCounts {
    DECLARATIONS.get().borrow().counts(rec)
}

/// [`Declarations::entry`], refused from another task than the UI task.
pub(crate) fn entry(owner: u8, index: u32, out: Wanted<'_>) -> i32 {
    if on_other_task() {
        return E_CONTEXT;
    }
    DECLARATIONS.get().borrow().entry(owner, index, out)
}

/// Test only: nothing held, as when no record is in use.
#[cfg(test)]
pub(crate) fn reset() {
    *DECLARATIONS.get().borrow_mut() = Declarations::new()
}

#[cfg(test)]
mod tests;
