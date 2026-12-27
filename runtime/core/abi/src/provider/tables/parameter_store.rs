use crate::binding::TargetId;
use crate::core_api::CoreApi;
use crate::parameter::{ParameterInfo, Row, Track};
use crate::provider::{code, ParameterStore, Provider};
use crate::provider::{Enter, Plain};
use core::ffi::c_void;
use dkrt_sdk::{E_BUSY, E_NOT_FOUND, OK};

/// The newest version of the parameter store part the core knows.
pub const PARAMETERS_NEWEST: u16 = 1;

/// The parameter store part, version 1 (tag `PART_PARAMETERS`). Each function answers 0 or a status; `find` and `id_at` answer `E_NOT_FOUND` for "no such one", which is
/// no refusal.
#[repr(C)]
pub struct ParameterStoreV1 {
    pub find: unsafe extern "C" fn(*mut c_void, *const c_void, u32, u32, *mut u32) -> i32,
    pub id_at: unsafe extern "C" fn(*mut c_void, *const c_void, u32, *mut TargetId) -> i32,
    pub info: unsafe extern "C" fn(*mut c_void, *const c_void, u32, *mut ParameterInfo) -> i32,
    pub row_code: unsafe extern "C" fn(*mut c_void, *const c_void, u32, u32, *mut u32) -> i32,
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
            find: find::<C, P, G>,
            id_at: id_at::<C, P, G>,
            info: info::<C, P, G>,
            row_code: row_code::<C, P, G>,
        }
    }
}

/// The answer of a function that may find nothing: `E_BUSY` when the owner cannot be entered.
unsafe fn found<P, T, G: Enter<P>>(
    inst: *mut c_void,
    out: *mut T,
    f: impl FnOnce(&mut P) -> Option<T>,
) -> i32 {
    match G::enter(inst, Err(E_BUSY), |p| Ok(f(p))) {
        Ok(Some(value)) => {
            out.write(value);
            OK
        }
        Ok(None) => E_NOT_FOUND,
        Err(status) => status,
    }
}

unsafe extern "C" fn find<C: CoreApi, P: Provider<C> + ParameterStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    module: u32,
    item: u32,
    out: *mut u32,
) -> i32 {
    found::<P, u32, G>(inst, out, |p| {
        p.find(&*(core as *const C), TargetId::new(module, item))
            .map(|row| row.0)
    })
}

unsafe extern "C" fn id_at<C: CoreApi, P: Provider<C> + ParameterStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    index: u32,
    out: *mut TargetId,
) -> i32 {
    found::<P, TargetId, G>(inst, out, |p| p.id_at(&*(core as *const C), index))
}

unsafe extern "C" fn info<C: CoreApi, P: Provider<C> + ParameterStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    row: u32,
    out: *mut ParameterInfo,
) -> i32 {
    found::<P, ParameterInfo, G>(inst, out, |p| Some(p.info(&*(core as *const C), Row(row))))
}

unsafe extern "C" fn row_code<C: CoreApi, P: Provider<C> + ParameterStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    row: u32,
    track: u32,
    out: *mut u32,
) -> i32 {
    let answer = G::enter(inst, Err(E_BUSY), |p: &mut P| {
        p.row_code(&*(core as *const C), Row(row), Track(track))
    });
    if let Ok(found) = answer {
        out.write(found.0);
    }
    code(answer.map(|_| ()))
}
