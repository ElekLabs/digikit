//! The exports of the file (`dk_midi_*`): the owner and the pointers, nothing else. Without the owner (a call of the service is running) a call is refused with `E_BUSY`.
use crate::DK_SVC_OWNER;
use dkrt_sdk::{E_BUSY, E_RANGE};
use dkrt_svc_midi::{on_ui_task, Mapping, Row};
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

/// `dk_midi_save`.
///
/// # Safety
/// `mapping` is NULL or a `dk_midi_mapping`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_save(mapping: *const u8, slot: u32) -> i32 {
    // SAFETY: the caller's struct
    let Some(mapping) = (unsafe { mapping.cast::<Mapping>().as_ref() }) else {
        return E_RANGE;
    };
    DK_SVC_OWNER
        .with(|s| s.save(&ImportCore, mapping, slot))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |slot| slot as i32)
}

/// `dk_midi_delete`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_midi_delete(slot: u32) -> i32 {
    DK_SVC_OWNER
        .with(|s| s.delete(&ImportCore, slot))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |()| 0)
}

/// `dk_midi_revision`: 0 from another task.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_midi_revision() -> u32 {
    if on_ui_task(&ImportCore).is_err() {
        return 0;
    }
    DK_SVC_OWNER.with(|s| s.revision()).unwrap_or(0)
}
