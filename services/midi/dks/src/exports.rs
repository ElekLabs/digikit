//! The exports of the file (`dk_midi_*`): the owner and the pointers, nothing else. Without the owner (a call of the service is running) a call is refused with `E_BUSY`.
use crate::{Fw, DK_SVC_OWNER};
use dkrt_sdk::{E_BUSY, E_RANGE};
use dkrt_svc_midi::{
    actions, on_ui_task, stock_names, Action, LearnState, Mapping, Row, StockNames,
};
use dkrt_svc_rt::dkrt_abi::binding::TargetId;
use dkrt_svc_rt::ImportCore;

/// `dk_midi_list`.
///
/// # Safety
/// `out` is NULL or has room for `max` rows.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_list(first: u32, out: *mut u8, max: u32) -> i32 {
    if out.is_null() {
        return E_RANGE;
    }
    // no more rows than there are slots
    let max = (max as usize).min(dkrt_svc_midi::mappings::SLOTS);
    // SAFETY: the caller's array of at least `max` rows
    let out = unsafe { core::slice::from_raw_parts_mut(out.cast::<Row>(), max) };
    DK_SVC_OWNER
        .with(|s| s.list(&ImportCore, first, out))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |n| n as i32)
}

/// `dk_midi_add`.
///
/// # Safety
/// `mapping` is NULL or a `dk_midi_mapping`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_add(mapping: *const u8) -> i32 {
    // SAFETY: the caller's struct
    let Some(mapping) = (unsafe { mapping.cast::<Mapping>().as_ref() }) else {
        return E_RANGE;
    };
    DK_SVC_OWNER
        .with(|s| s.add(&ImportCore, mapping))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |slot| slot as i32)
}

/// `dk_midi_change`.
///
/// # Safety
/// `seen` is NULL or a `dk_midi_row`; `mapping` is NULL or a `dk_midi_mapping`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_change(seen: *const u8, mapping: *const u8) -> i32 {
    // SAFETY: the caller's structs
    let (seen, mapping) = unsafe {
        (
            seen.cast::<Row>().as_ref(),
            mapping.cast::<Mapping>().as_ref(),
        )
    };
    let (Some(seen), Some(mapping)) = (seen, mapping) else {
        return E_RANGE;
    };
    DK_SVC_OWNER
        .with(|s| s.change(&ImportCore, seen, mapping))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |slot| slot as i32)
}

/// `dk_midi_delete`.
///
/// # Safety
/// `seen` is NULL or a `dk_midi_row`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_delete(seen: *const u8) -> i32 {
    // SAFETY: the caller's struct
    let Some(seen) = (unsafe { seen.cast::<Row>().as_ref() }) else {
        return E_RANGE;
    };
    DK_SVC_OWNER
        .with(|s| s.delete(&ImportCore, seen))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |()| 0)
}

/// `dk_midi_actions`.
///
/// # Safety
/// `out` is NULL or has room for `max` actions.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_actions(first: u32, out: *mut u8, max: u32) -> i32 {
    if out.is_null() {
        return E_RANGE;
    }
    // SAFETY: the caller's array of at least `max` entries
    let out = unsafe { core::slice::from_raw_parts_mut(out.cast::<Action>(), max as usize) };
    actions(&ImportCore, &Fw::default(), first, out).map_or_else(|status| status, |n| n as i32)
}

/// `dk_midi_revision`: 0 from another task.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_midi_revision() -> u32 {
    if on_ui_task(&ImportCore).is_err() {
        return 0;
    }
    DK_SVC_OWNER.with(|s| s.revision()).unwrap_or(0)
}

/// `dk_midi_learn_start`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_midi_learn_start() -> i32 {
    DK_SVC_OWNER
        .with(|s| s.learn_start(&ImportCore))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |()| 0)
}

/// `dk_midi_learn_stop`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_midi_learn_stop() -> i32 {
    DK_SVC_OWNER
        .with(|s| s.learn_stop(&ImportCore))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |()| 0)
}

/// `dk_midi_learn_action`.
///
/// # Safety
/// `action` is NULL or a `dk_param_id`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_learn_action(action: *const u8) -> i32 {
    // SAFETY: the caller's struct
    let Some(&action) = (unsafe { action.cast::<TargetId>().as_ref() }) else {
        return E_RANGE;
    };
    DK_SVC_OWNER
        .with(|s| s.learn_action(&ImportCore, action))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |()| 0)
}

/// `dk_midi_learn_show`.
///
/// # Safety
/// `out` is NULL or a `dk_midi_learn`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_learn_show(out: *mut u8) -> i32 {
    // SAFETY: the caller's struct
    unsafe { give(out, true) }
}

/// `dk_midi_learn_state`.
///
/// # Safety
/// `out` is NULL or a `dk_midi_learn`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_learn_state(out: *mut u8) -> i32 {
    // SAFETY: the caller's struct
    unsafe { give(out, false) }
}

/// The state into the caller's struct.
///
/// # Safety
/// `out` is NULL or a `dk_midi_learn`.
unsafe fn give(out: *mut u8, shown: bool) -> i32 {
    // SAFETY: the caller's struct
    let Some(out) = (unsafe { out.cast::<LearnState>().as_mut() }) else {
        return E_RANGE;
    };
    DK_SVC_OWNER
        .with(|s| s.learn_read(&ImportCore, shown, out))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |()| 0)
}

/// `dk_midi_names`.
///
/// # Safety
/// `mapping` is NULL or a `dk_midi_mapping`; `out` is NULL or a `dk_midi_knob_names`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_names(mapping: *const u8, out: *mut u8) -> i32 {
    // SAFETY: the caller's struct
    let Some(mapping) = (unsafe { mapping.cast::<Mapping>().as_ref() }) else {
        return E_RANGE;
    };
    if out.is_null() {
        return E_RANGE;
    }
    if let Err(status) = on_ui_task(&ImportCore) {
        return status;
    }
    match stock_names(&Fw, &ImportCore, mapping) {
        Ok(names) => {
            // SAFETY: the caller's struct
            unsafe { out.cast::<StockNames>().write(names) };
            0
        }
        Err(status) => status,
    }
}
