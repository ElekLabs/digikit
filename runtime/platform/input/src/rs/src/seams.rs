//! The C seams over the one KeyCapture of the image: `key_walk` for `key-walk.s`, the rest through the info table (`keys_info.rs`) for core/ui and the services.

use crate::image::{key_capture_state, key_dropped, key_slots};
use core::ffi::c_void;
use dkrt_sdk::logk;
use dkrt_input_keys::{
    KeyFlags, KeyWalk, PanelCode, RouteFn, SubscribeError, Subscriber, ViewCookie,
};

/// `key_subscribe` result codes: the slot, or one of these.
const KEYS_FULL: i32 = -1;
const KEYS_DUPLICATE: i32 = -2;
const KEYS_NONE: i32 = -3;
const KEYS_OK: i32 = 0;

/// The walk of the image, called by `key-walk.s` with the walker's arguments: 1 when the event is consumed (the hook returns 1 to the walker's caller), 0 when the stock walker runs.
///
/// # Safety
/// `vc` and `event` are what the firmware's key walker was called with.
#[no_mangle]
pub unsafe extern "C" fn key_walk(vc: *mut c_void, event: *const c_void) -> u32 {
    let walk = KeyWalk::new(key_capture_state.get(), key_slots.get());
    u32::from(walk.run(vc, event).is_consume())
}

/// Puts `subscriber` in the first free slot: the slot, or `KEYS_FULL`, `KEYS_DUPLICATE` or `KEYS_NONE` (null) with nothing changed.
#[no_mangle]
pub extern "C" fn key_subscribe(subscriber: Option<Subscriber>) -> i32 {
    let Some(subscriber) = subscriber else {
        return KEYS_NONE;
    };
    match key_slots.get().subscribe(subscriber) {
        Ok(slot) => slot.index() as i32,
        Err(SubscribeError::Full) => KEYS_FULL,
        Err(SubscribeError::Duplicate) => KEYS_DUPLICATE,
    }
}

/// Frees the slot of `subscriber`: `KEYS_OK`, or `KEYS_NONE` when it holds none (or is null).
#[no_mangle]
pub extern "C" fn key_unsubscribe(subscriber: Option<Subscriber>) -> i32 {
    match subscriber {
        Some(subscriber) if key_slots.get().unsubscribe(subscriber) => KEYS_OK,
        _ => KEYS_NONE,
    }
}

/// 1 when the event being walked is a press of `code` that nobody has taken.
#[no_mangle]
pub extern "C" fn key_new_down(code: u32) -> i32 {
    i32::from(key_capture_state.get().is_new_down(PanelCode::new(code)))
}

/// A module view took the new down `code`: its entry becomes the view of `cookie`.
#[no_mangle]
pub extern "C" fn key_claim(code: u32, cookie: u32) {
    key_capture_state
        .get()
        .claim_view(PanelCode::new(code), ViewCookie::from_raw(cookie));
}

/// The function that delivers an event to the view of a cookie (null: none).
#[no_mangle]
pub extern "C" fn key_route_set(route: Option<RouteFn>) {
    key_capture_state.get().set_route(route);
}

/// The view of `cookie` lost its keys: `call` delivers the synthetic ups first.
#[no_mangle]
pub extern "C" fn key_unwind(cookie: u32, call: u32) {
    key_capture_state
        .get()
        .unwind(ViewCookie::from_raw(cookie), call != 0);
}

extern "C" {
    /// The runtime's log call, which the image link resolves by name (the same symbol core/ui's C code calls).
    fn dk_log_event(kind: u32, flags: u32, args: *const u32);
}

/// The decoder dropped the release of key `code` (`key-release.s`, in the panel interrupt): the record to push on the UI queue, or null when every slot is in use (counted lost).
#[no_mangle]
pub extern "C" fn key_dropped_post(code: u32, flags: u32, time: u32) -> *const c_void {
    key_dropped
        .post(code, flags, time)
        .unwrap_or(core::ptr::null())
}

/// The consumer that the platform's UI loop calls for every record of the type 0x80 it pops (the registry `ui_record_consumers` of core/platform, filled by this module): the release
/// the record holds is delivered to the subscribers and the capture. A record that is not one of ours is ignored.
///
/// # Safety
/// `record` is the item the UI loop popped.
#[no_mangle]
pub unsafe extern "C" fn key_dropped_take(record: *const c_void) {
    if let Some(lost) = key_dropped.first_loss() {
        // the store was full at least once: logged here, in the UI task, once (the interrupt that lost the release cannot log)
        let args = [lost, 0, 0, 0, 0];
        dk_log_event(logk::DROPPED_RELEASE_LOST as u32, u32::from(logk::F_KEEP), args.as_ptr());
    }
    if let Some(dropped) = key_dropped.take(record) {
        KeyWalk::new(key_capture_state.get(), key_slots.get())
            .deliver_dropped(PanelCode::new(dropped.code), KeyFlags::new(dropped.flags));
    }
}
