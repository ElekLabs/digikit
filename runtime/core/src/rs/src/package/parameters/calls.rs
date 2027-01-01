//! The C calls `dk_param_*` of <dk/platform/parameters.h>. Each one gathers the facts of the call and passes on to `Parameters`.
use super::firmware::{mode_key_held, Firmware};
use crate::package::core_api::REAL_CORE;
use crate::package::handlers::services;
use crate::package::resident::state::on_other_task;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::{ParameterInfo, Track, TrackLimits};
use dkrt_abi::provider::Status;
use dkrt_abi::ui_task::UiTask;
use dkrt_parameters::{Device, Located, Moment, Parameters, Stores, Write};
use dkrt_sdk::{E_CONTRACT, OK};

/// The one parameter store of the device: the UI task's (a call from another task is refused before it changes anything).
static PARAMETERS: UiTask<Parameters> = UiTask::new(Parameters::new());

/// The most bytes read of an id a module passes; a longer one names nothing.
const ID_MAX: usize = 64;

/// The facts of this call. One copy for all the calls.
#[inline(never)]
fn moment() -> Moment<fn() -> bool> {
    Moment::new(
        !on_other_task(),
        TrackLimits::of(REAL_CORE.device_id()),
        mode_key_held,
    )
}

#[inline(always)]
fn stores() -> Stores {
    Stores::new(services())
}

/// Write the answer to `out`, or return the refusal and leave `out` as it was.
unsafe fn answer<T>(out: *mut T, result: Result<T, Status>) -> i32 {
    match result {
        Ok(value) => {
            out.write(value);
            OK
        }
        Err(status) => status,
    }
}

/// The status of a call that answers nothing else.
fn code(result: Result<(), Status>) -> i32 {
    match result {
        Ok(()) => OK,
        Err(status) => status,
    }
}

/// `CoreApi::parameter_code`: the declared parameter, and the question to the store that owns it.
pub(crate) fn code_of(target: TargetId, track: u32) -> i32 {
    let mut info = ParameterInfo::EMPTY;
    let stores = stores();
    let at = Located::find(&REAL_CORE, target, &mut info);
    match at.and_then(|at| at.row(&stores, Some(Track(track)), &mut info)) {
        Ok(code) => code.0 as i32,
        Err(status) => status,
    }
}

/// Once per UI pass, after the modules' ticks: the redraw that a set value asked for.
pub(crate) fn flush() {
    PARAMETERS.get().flush(&Firmware);
}

/// # Safety
/// `module` and `id` are NUL-terminated strings; `out` is writable.
pub unsafe extern "C" fn dk_param_find(
    module: *const u8,
    id: *const u8,
    out: *mut TargetId,
) -> i32 {
    if module.is_null() || id.is_null() || out.is_null() {
        return E_CONTRACT;
    }
    let text = |p| core::slice::from_raw_parts(p, dkrt_abi::mem::cstr_len(p, ID_MAX));
    answer(
        out,
        PARAMETERS
            .get()
            .find(&REAL_CORE, &moment(), text(module), text(id)),
    )
}

/// # Safety
/// `p` is readable and writable.
pub unsafe extern "C" fn dk_param_next(p: *mut TargetId) -> i32 {
    if p.is_null() {
        return E_CONTRACT;
    }
    answer(
        p,
        PARAMETERS.get().next(&REAL_CORE, &stores(), &moment(), *p),
    )
}

/// # Safety
/// `out` is writable.
pub unsafe extern "C" fn dk_param_info(p: TargetId, out: *mut ParameterInfo) -> i32 {
    let Some(out) = out.as_mut() else {
        return E_CONTRACT;
    };
    code(PARAMETERS.get().info(
        &Device::new(&REAL_CORE, &stores(), &Firmware),
        &moment(),
        p,
        out,
    ))
}

/// # Safety
/// `value` is writable.
pub unsafe extern "C" fn dk_param_get(p: TargetId, track: u32, value: *mut i32) -> i32 {
    if value.is_null() {
        return E_CONTRACT;
    }
    let got = PARAMETERS.get().get(
        &Device::new(&REAL_CORE, &stores(), &Firmware),
        &moment(),
        p,
        Track(track),
    );
    answer(value, got)
}

pub extern "C" fn dk_param_set(p: TargetId, track: u32, value: i32) -> i32 {
    write(p, track, value, Write::Base)
}

pub extern "C" fn dk_param_turn(p: TargetId, track: u32, value: i32) -> i32 {
    write(p, track, value, Write::Turn)
}

pub extern "C" fn dk_param_receive(p: TargetId, track: u32, value: i32) -> i32 {
    write(p, track, value, Write::Received)
}

#[inline(never)]
fn write(p: TargetId, track: u32, value: i32, write: Write) -> i32 {
    code(PARAMETERS.get().set(
        &Device::new(&REAL_CORE, &stores(), &Firmware),
        &moment(),
        p,
        Track(track),
        value,
        write,
    ))
}

#[cfg(test)]
mod tests;
