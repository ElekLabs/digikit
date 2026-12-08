//! The views of the resident statics.
use crate::boot::DKRT_BOOT;
use crate::state::{DKRT_INDEX, DKRT_STATE};
use core::ptr::addr_of_mut;
use dkrt_abi::resident::{Group, Views};
use dkrt_abi::runtime_state::PackageState;

pub(super) static VIEWS: Group<Views> = Group::new(Views {
    // the package's view of `State` has the arena's words opaque: the same layout (`runtime_state` tests)
    state: addr_of_mut!(DKRT_STATE) as *mut PackageState,
    boot_info: addr_of_mut!(DKRT_BOOT),
    index: addr_of_mut!(DKRT_INDEX),
});
