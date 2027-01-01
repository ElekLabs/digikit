//! The exports of the file (`dk_device_knobs_*`): the owner and the pointers, nothing else. Without the owner (a call of the service is running) a call is refused.
use crate::DK_SVC_OWNER;
use dkrt_sdk::{E_BUSY, E_RANGE};
use dkrt_svc_device_knobs::{Host, Turn};
use dkrt_svc_rt::dkrt_abi::binding::TargetId;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::parameter::{Track, TrackLimits};
use dkrt_svc_rt::ImportCore;

/// `dk_device_knobs_first`.
///
/// # Safety
/// `out` is NULL or a `dk_param_id`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_device_knobs_first(track: u32, out: *mut u8) -> i32 {
    // SAFETY: the caller's struct
    let Some(out) = (unsafe { out.cast::<TargetId>().as_mut() }) else {
        return E_RANGE;
    };
    // the analog tracks and the FX track are never named
    if !TrackLimits::of(ImportCore.device_id()).is_some_and(|l| track < l.sound_tracks) {
        return E_RANGE;
    }
    DK_SVC_OWNER
        .with(|s| s.first(&ImportCore, Track(track)))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(
            |status| status,
            |id| {
                *out = id;
                0
            },
        )
}

/// `dk_device_knobs_live_kit`: 0 while the service is busy or there is no project.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_device_knobs_live_kit() -> u32 {
    DK_SVC_OWNER.with(|s| s.host().live_kit()).unwrap_or(0)
}

/// `dk_device_knobs_live_pattern`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_device_knobs_live_pattern() -> i32 {
    DK_SVC_OWNER
        .with(|s| i32::try_from(s.host().pattern()).unwrap_or(0))
        .unwrap_or(E_BUSY)
}

/// `dk_device_knobs_sound_mark`.
///
/// # Safety
/// `out` is NULL or a word.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_device_knobs_sound_mark(track: u32, out: *mut u32) -> i32 {
    // SAFETY: the caller's word
    let Some(out) = (unsafe { out.as_mut() }) else {
        return E_RANGE;
    };
    if !TrackLimits::of(ImportCore.device_id()).is_some_and(|l| track < l.sound_tracks) {
        return E_RANGE;
    }
    DK_SVC_OWNER
        .with(|s| s.sound_mark(&ImportCore, Track(track)))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(
            |status| status,
            |mark| {
                *out = mark;
                0
            },
        )
}

/// `dk_device_knobs_replaced`.
///
/// # Safety
/// `out` is NULL or a word.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_device_knobs_replaced(kit: u32, out: *mut u32) -> i32 {
    // SAFETY: the caller's word
    let Some(out) = (unsafe { out.as_mut() }) else {
        return E_RANGE;
    };
    DK_SVC_OWNER
        .with(|s| s.replaced(&ImportCore, kit))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(
            |status| status,
            |tracks| {
                *out = tracks;
                0
            },
        )
}

/// `dk_device_knobs_replaced_take`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_device_knobs_replaced_take(kit: u32, tracks: u32) -> i32 {
    DK_SVC_OWNER
        .with(|s| s.take_replaced(&ImportCore, kit, tracks))
        .unwrap_or(Err(E_BUSY))
        .map_or_else(|status| status, |()| 0)
}

/// `dk_device_knobs_turn_target`: the [`Turn`] of now as a number.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_device_knobs_turn_target() -> i32 {
    DK_SVC_OWNER
        .with(|s| Turn::now(s.host(), ImportCore.device_id()) as i32)
        .unwrap_or(E_BUSY)
}
