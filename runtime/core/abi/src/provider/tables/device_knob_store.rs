use crate::core_api::CoreApi;
use crate::parameter::{ParameterInfo, RowCode, Track};
use crate::provider::{code, DeviceKnobStore, Provider, Status};
use crate::provider::{Enter, Plain};
use core::ffi::c_void;
use dkrt_sdk::E_BUSY;

/// The newest version of the knob store part the core knows.
pub const DEVICE_KNOBS_NEWEST: u16 = 2;

/// The item of a question about the first knob.
pub(in crate::provider) const NO_ITEM: u32 = u32::MAX;

/// The knob store part, version 1 (tag `PART_DEVICE_KNOBS`): `DeviceKnobStore::next` and `DeviceKnobStore::knob`, which answer 0 or a status.
#[repr(C)]
pub struct DeviceKnobStoreV1 {
    pub next: unsafe extern "C" fn(*mut c_void, *const c_void, u32, *mut u32) -> i32,
    pub knob: unsafe extern "C" fn(
        *mut c_void,
        *const c_void,
        u32,
        u32,
        *mut ParameterInfo,
        *mut u32,
    ) -> i32,
}

// A table is immutable static data.
unsafe impl Sync for DeviceKnobStoreV1 {}

/// `DeviceKnobStore::code`, which answers 0 or a status.
pub type DeviceKnobCode =
    unsafe extern "C" fn(*mut c_void, *const c_void, u32, u32, *mut u32) -> i32;

/// The knob store part, version 2: version 1, then `DeviceKnobStore::code`. The core still accepts version 1 and then asks `knob` for the number.
#[repr(C)]
pub struct DeviceKnobStoreV2 {
    pub v1: DeviceKnobStoreV1,
    pub code: DeviceKnobCode,
}

// A table is immutable static data.
unsafe impl Sync for DeviceKnobStoreV2 {}

impl DeviceKnobStoreV2 {
    /// The table of owner object `P`.
    pub const fn of<P: Provider<C> + DeviceKnobStore<C>, C: CoreApi + 'static>() -> DeviceKnobStoreV2
    {
        Self::of_in::<P, C, Plain>()
    }

    /// As `of`, with the way a function reaches the instance (`DeviceKnobStoreV1::of_in`).
    pub const fn of_in<P: Provider<C> + DeviceKnobStore<C>, C: CoreApi + 'static, G: Enter<P>>(
    ) -> DeviceKnobStoreV2 {
        DeviceKnobStoreV2 {
            v1: DeviceKnobStoreV1::of_in::<P, C, G>(),
            code: row_code::<C, P, G>,
        }
    }
}

impl DeviceKnobStoreV1 {
    /// The table of owner object `P`.
    pub const fn of<P: Provider<C> + DeviceKnobStore<C>, C: CoreApi + 'static>() -> DeviceKnobStoreV1
    {
        Self::of_in::<P, C, Plain>()
    }

    /// As `of`, with the way a function reaches the instance: `G` (`Enter`; the service file's own `service!` gives the owner's guard).
    pub const fn of_in<P: Provider<C> + DeviceKnobStore<C>, C: CoreApi + 'static, G: Enter<P>>(
    ) -> DeviceKnobStoreV1 {
        DeviceKnobStoreV1 {
            next: next::<C, P, G>,
            knob: knob::<C, P, G>,
        }
    }
}

unsafe extern "C" fn next<C: CoreApi, P: Provider<C> + DeviceKnobStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    after: u32,
    out: *mut u32,
) -> i32 {
    let answer = G::enter(inst, Err(E_BUSY), |p: &mut P| {
        let after = (after != NO_ITEM).then_some(after);
        p.next(&*(core as *const C), after)
    });
    if let Ok(item) = answer {
        out.write(item);
    }
    code(answer.map(|_| ()))
}

unsafe extern "C" fn knob<C: CoreApi, P: Provider<C> + DeviceKnobStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    item: u32,
    track: u32,
    info: *mut ParameterInfo,
    out: *mut u32,
) -> i32 {
    let answer: Result<RowCode, Status> = G::enter(inst, Err(E_BUSY), |p: &mut P| {
        let track = (track != super::parameter_store::NO_TRACK).then_some(Track(track));
        p.knob(&*(core as *const C), item, track, &mut *info)
    });
    if let Ok(found) = answer {
        out.write(found.0);
    }
    code(answer.map(|_| ()))
}

unsafe extern "C" fn row_code<C: CoreApi, P: Provider<C> + DeviceKnobStore<C>, G: Enter<P>>(
    inst: *mut c_void,
    core: *const c_void,
    item: u32,
    track: u32,
    out: *mut u32,
) -> i32 {
    let answer: Result<RowCode, Status> = G::enter(inst, Err(E_BUSY), |p: &mut P| {
        let track = (track != super::parameter_store::NO_TRACK).then_some(Track(track));
        p.code(&*(core as *const C), item, track)
    });
    if let Ok(found) = answer {
        out.write(found.0);
    }
    code(answer.map(|_| ()))
}
