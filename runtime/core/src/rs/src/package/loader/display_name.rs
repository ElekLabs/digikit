//! The name a person reads of a loaded content module: the `NAME` entry of its header table. The one read of it, for the DIGIKIT menu's rows and for a service that lists modules.

use super::*;
use dkheader::{tag, DisplayName, DISPLAY_NAME_BYTES};
use dkrt_sdk::module_owner::ModuleOwner;

/// The name of the module at selection index `at`; `None` for a file without one, a file the plan refused and an index past the selection.
pub(crate) fn display_name(at: u32) -> Option<DisplayName> {
    let mut item = [0u8; DISPLAY_NAME_BYTES];
    let _ = header_items(at, tag::NAME, &mut item);
    DisplayName::read(&item)
}

/// `display_name` of the content module in record `owner - 1`; `None` for an owner that names no content module's record.
///
/// # Safety
/// The UI task, which owns the loader's state.
pub(crate) unsafe fn module_title(owner: u8) -> Option<DisplayName> {
    let record = usize::from(owner).checked_sub(1)?;
    let owner = ModuleOwner::of_record(record).filter(|_| record < PROVIDER_BASE)?;
    let at = loader().sel_of(usize::from(owner.id() - 1));
    display_name(u32::from(at))
}
