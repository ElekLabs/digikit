use crate::core_api::CoreApi;
use crate::parameter::{ParameterPlace, ParameterRange, Track};
use crate::provider::{code, ParameterStore, Provider};
use crate::provider::{Enter, Plain};
use core::ffi::c_void;
use dkrt_sdk::E_BUSY;

/// The newest version of the parameter store part the core knows.
pub const PARAMETERS_NEWEST: u16 = 1;

/// The track of a question about no track.
pub(in crate::provider) const NO_TRACK: u32 = u32::MAX;

/// The parameter store part, version 1 (tag `PART_PARAMETERS`): `ParameterStore::row_code`, which answers 0 or a status.
#[repr(C)]
pub struct ParameterStoreV1 {
    pub row_code: unsafe extern "C" fn(
        *mut c_void,
        *const c_void,
        *const ParameterPlace,
        u32,
        *mut ParameterRange,
        *mut u32,
    ) -> i32,
}

// A table is immutable static data.
unsafe impl Sync for ParameterStoreV1 {}

impl ParameterStoreV1 {
    /// The table of owner object `P`.
    pub const fn of<P: Provider<C> + ParameterStore<C>, C: CoreApi + 'static>() -> ParameterStoreV1
    {
        Self::of_in::<P, C, Plain>()
    }

    /// As `of`, with the way a function reaches the instance: `G` (`Enter`; the service file's own `service!` gives the owner's guard).
    pub const fn of_in<P: Provider<C> + ParameterStore<C>, C: CoreApi + 'static, G: Enter<P>>(
    ) -> ParameterStoreV1 {
        ParameterStoreV1 {
            row_code: row_code::<C, P, G>,
        }
    }
}

unsafe extern "C" fn row_code<C: CoreApi, P: Provider<C> + ParameterStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    at: *const ParameterPlace,
    track: u32,
    range: *mut ParameterRange,
    out: *mut u32,
) -> i32 {
    let answer = G::enter(inst, Err(E_BUSY), |p: &mut P| {
        let track = (track != NO_TRACK).then_some(Track(track));
        p.row_code(&*(core as *const C), &*at, track, &mut *range)
    });
    if let Ok(found) = answer {
        out.write(found.0);
    }
    code(answer.map(|_| ()))
}
