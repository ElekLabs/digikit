use crate::core_api::CoreApi;
use crate::provider::{Enter, Provider, Step};
use core::ffi::c_void;

/// The newest version of the let-go part the core knows.
pub const LET_GO_NEWEST: u16 = 1;

/// The let-go part, version 1 (tag `PART_LET_GO`): `Provider::let_go`, as [`Step::code`]. A part of its own, so that a runtime built before it ignores it and a service
/// file built before it has none, which counts as `Done`.
#[repr(C)]
pub struct LetGoV1 {
    pub let_go: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32,
}

// A table is immutable static data.
unsafe impl Sync for LetGoV1 {}

impl LetGoV1 {
    /// The table of owner object `P` over core `C`.
    pub const fn of<P: Provider<C>, C: CoreApi + 'static>() -> LetGoV1 {
        Self::of_in::<P, C, crate::provider::Plain>()
    }

    /// As `of`, with the way a function reaches the instance (`Enter`).
    pub const fn of_in<P: Provider<C>, C: CoreApi + 'static, G: Enter<P>>() -> LetGoV1 {
        LetGoV1 {
            let_go: let_go::<C, P, G>,
        }
    }
}

unsafe extern "C" fn let_go<C: CoreApi, P: Provider<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
) -> i32 {
    // a call that arrives inside another one has not let go yet
    G::enter(inst, Step::PENDING, |p: &mut P| {
        p.let_go(&*(core as *const C)).code()
    })
}
