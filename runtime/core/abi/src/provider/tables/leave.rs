use crate::core_api::CoreApi;
use crate::provider::{code, Enter, Provider};
use core::ffi::c_void;
use dkrt_sdk::E_BUSY;

/// The newest version of the leave part the core knows.
pub const LEAVE_NEWEST: u16 = 1;

/// The leave part, version 1 (tag `PART_LEAVE`): `Provider::can_leave`, 1 for yes, and `Provider::can_detach`, a status. It is a part of its own and not a field of the
/// lifecycle table: a service file that was built before it has no such part, so it stays up and a module's take-down asks its `can_stop`, as it always did. An older
/// runtime ignores the tag.
#[repr(C)]
pub struct LeaveV1 {
    pub can_leave: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32,
    pub can_detach: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32,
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
            can_detach: can_detach::<C, P, G>,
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

unsafe extern "C" fn can_detach<C: CoreApi, P: Provider<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
) -> i32 {
    // as `can_stop`: a call that arrives inside another one is busy
    G::enter(inst, E_BUSY, |p: &mut P| {
        code(p.can_detach(&*(core as *const C)))
    })
}
