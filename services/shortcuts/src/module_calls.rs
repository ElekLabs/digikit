//! The calls a module makes (`dk_shortcuts_*` of `<dk/platform/shortcuts.h>`): the typed form of the `Query` and `Command` parts, over the same owners. The service file
//! (`dks/src/exports`) turns a C pointer into the arguments here. All run in the UI task: another task is refused (`E_CONTEXT`) and nothing changes.
mod capture;
mod capture_result;
mod check_result;
mod entry;
mod key_verdict;
mod list;
mod listing;
mod mode;

pub use capture_result::CaptureResult;
pub use check_result::CheckResult;
pub use entry::{
    Entry, MARK_CHANGED, MARK_CLASH, MARK_GROUP, MARK_INACTIVE, MARK_NO_GROUP, MARK_NO_ROOM,
    MARK_PAGE_ONLY, MARK_STOCK, MODULE_BYTES,
};
pub use key_verdict::{CAPTURE_CLASH, CAPTURE_INACTIVE, CAPTURE_STOCK, CHECK_SAME_KEY};
pub use mode::{begin_mode, end_mode, ModeKeyDecl};

use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_CONTRACT, E_RANGE};

/// `Ok` in the UI task. The core refuses its binding reads from another task, so an empty read asks which task this is.
pub fn on_ui_task<C: CoreApi>(core: &C) -> Result<(), Status> {
    core.actions(0, &mut []).map(|_| ())
}

/// The check of a struct the caller gives to be filled: not null (`E_RANGE`), and its first word, the `size` the caller set, is that of a layout this service knows (`E_CONTRACT`; there
/// is one).
///
/// # Safety
/// `out` is null or points at the caller's struct of at least 4 bytes.
unsafe fn sized<T>(out: *const T) -> Result<(), Status> {
    if out.is_null() {
        return Err(E_RANGE);
    }
    if out.cast::<u32>().read_unaligned() as usize != core::mem::size_of::<T>() {
        return Err(E_CONTRACT);
    }
    Ok(())
}
