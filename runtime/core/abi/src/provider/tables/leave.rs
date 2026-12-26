use crate::core_api::CoreApi;
use crate::provider::{Enter, Provider};
use core::ffi::c_void;

/// The newest version of the leave part the core knows.
pub const LEAVE_NEWEST: u16 = 1;

/// The leave part, version 1 (tag `PART_LEAVE`): `Provider::can_leave`, 1 for yes. It is a part of its own and not a field of the lifecycle table: a service file that was
/// built before it has no such part and stays up, as it always did, and an older runtime ignores the tag.
#[repr(C)]
pub struct LeaveV1 {
    pub can_leave: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32,
}

// A table is immutable static data.
unsafe impl Sync for LeaveV1 {}

impl LeaveV1 {
    /// The table of owner object `P` over core `C`.
    pub const fn of<P: Provider<C>, C: CoreApi + 'static>() -> LeaveV1 {
        Self::of_in::<P, C, crate::provider::Plain>()
    }

    /// As `of`, with the way a function reaches the instance (`Enter`).
    pub const fn of_in<P: Provider<C>, C: CoreApi + 'static, G: Enter<P>>() -> LeaveV1 {
        LeaveV1 {
            can_leave: can_leave::<C, P, G>,
        }
    }
}

unsafe extern "C" fn can_leave<C: CoreApi, P: Provider<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
) -> i32 {
    // a call that arrives inside another one is answered "no": the service is asked again at the end of the next change
    G::enter(inst, 0, |p: &mut P| {
        p.can_leave(&*(core as *const C)) as i32
    })
}
