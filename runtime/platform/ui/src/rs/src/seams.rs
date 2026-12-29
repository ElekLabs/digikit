//! The C ABI of `view_pool.h`: the same file on the device (crate `dkrt-ui`) and in the host test (`host/src/views_pool.rs`, through `#[path]`). Each takes the opaque pool (`ui_views *`); a null pool, and a pool that was never initialised, do nothing.

use core::ffi::c_void;
use dkrt_input_keys::KeyFlags;
use dkrt_ui_views::{
    KeyDefer, OpenError, SlotCookie, TopPage, ViewDesc, ViewFirmware, ViewHandle, ViewPool,
};

/// The pool behind the pointer a C caller holds.
///
/// # Safety
/// `pool` is null or points to a live `ViewPool` (`ui_views *`) that only the UI task uses.
unsafe fn pool<'a>(pool: *const ViewPool) -> Option<&'a ViewPool> {
    pool.as_ref()
}

/// Starts the pool over the firmware table `fw` and the defer queue `defer`, which stay alive as long as the pool is used; every slot is free.
///
/// # Safety
/// As [`pool`]; `fw` and `defer` are what `view_pool.h` says.
#[no_mangle]
pub unsafe extern "C" fn ui_views_init(
    p: *const ViewPool,
    fw: *const ViewFirmware,
    defer: *const KeyDefer,
) {
    if let Some(p) = pool(p) {
        p.init(fw, defer);
    }
}

/// 1 when the pool was initialised.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_ready(p: *const ViewPool) -> i32 {
    i32::from(pool(p).is_some_and(ViewPool::is_ready))
}

/// Opens the view of `desc` (or finds the open one of its `id`): 0 and the handle (never 0) in `*handle`, or the status that refused it, with `*handle` 0.
///
/// # Safety
/// As [`pool`]; `desc` is null or readable for the `size` that its first word names, and `handle` is writable.
#[no_mangle]
pub unsafe extern "C" fn ui_views_open(
    p: *const ViewPool,
    owner: usize,
    desc: *const ViewDesc,
    handle: *mut usize,
) -> i32 {
    *handle = 0;
    let Some(p) = pool(p) else {
        return OpenError::Context.status();
    };
    match ViewDesc::read(desc).and_then(|desc| p.open(owner, desc)) {
        Ok(view) => {
            *handle = view.raw();
            0
        }
        Err(refused) => refused.status(),
    }
}

/// Closes the view of `owner` with the `id` of `desc` (`*handle` 0), or opens it as `ui_views_open` does: 0, or the status that refused it.
///
/// # Safety
/// As [`ui_views_open`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_toggle(
    p: *const ViewPool,
    owner: usize,
    desc: *const ViewDesc,
    handle: *mut usize,
) -> i32 {
    *handle = 0;
    let Some(p) = pool(p) else {
        return OpenError::Context.status();
    };
    match ViewDesc::read(desc).and_then(|desc| p.toggle(owner, desc)) {
        Ok(view) => {
            *handle = view.map_or(0, ViewHandle::raw);
            0
        }
        Err(refused) => refused.status(),
    }
}

/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_close(p: *const ViewPool, handle: usize) {
    if let Some(p) = pool(p) {
        p.close(ViewHandle::from_raw(handle));
    }
}

/// Keeps the chord list of the view `handle` (static, `count` entries of `dk_chord`) and its `modal` flag: 0, or the status that refused it (the view keeps what it had).
///
/// # Safety
/// As [`pool`]; `chords` is kept, so it is static module memory.
#[no_mangle]
pub unsafe extern "C" fn ui_views_set_chords(
    p: *const ViewPool,
    handle: usize,
    chords: *const u8,
    count: u32,
    modal: u32,
) -> i32 {
    let Some(p) = pool(p) else {
        return OpenError::Context.status();
    };
    match p.set_chords(ViewHandle::from_raw(handle), chords, count, modal) {
        Ok(()) => 0,
        Err(status) => status,
    }
}

/// The owner of the view `handle` names; 0 for a handle that is no live view.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_owner(p: *const ViewPool, handle: usize) -> usize {
    pool(p).map_or(0, |p| p.owner_of(ViewHandle::from_raw(handle)))
}

/// PROBE: 1 and the owner, `can` word, LED id and value in `out` when the view of `slot` has a probe entry.
///
/// # Safety
/// As [`pool`]; `out` is four writable words.
#[no_mangle]
pub unsafe extern "C" fn ui_views_probe_led(p: *const ViewPool, slot: u32, out: *mut u32) -> i32 {
    match pool(p).and_then(|p| p.probe_led(slot)) {
        Some((owner, can, id, value)) => {
            out.cast::<[u32; 4]>().write([owner as u32, can, id, value]);
            1
        }
        None => 0,
    }
}

/// The module page on top of the firmware's view stack: 1 and the answer in `*out`, or 0 and `*out` as it was.
///
/// # Safety
/// As [`pool`]; `out` is writable.
#[no_mangle]
pub unsafe extern "C" fn ui_views_top_page(p: *const ViewPool, out: *mut TopPage) -> i32 {
    match pool(p).and_then(ViewPool::top_page) {
        Some(page) => {
            out.write(page);
            1
        }
        None => 0,
    }
}

/// How many views were closed.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_close_owner(p: *const ViewPool, owner: usize) -> u32 {
    pool(p).map_or(0, |p| p.close_owner(owner))
}

/// # Safety
/// As [`pool`]; `canvas` is the `dk_canvas` that the view's draw callback is to get.
#[no_mangle]
pub unsafe extern "C" fn ui_views_draw(p: *const ViewPool, slot: u32, canvas: *const c_void) {
    if let Some(p) = pool(p) {
        p.draw(slot, canvas);
    }
}

/// 1 when the new down is used.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_key(p: *const ViewPool, slot: u32, code: u32, flags: u32) -> i32 {
    pool(p).map_or(0, |p| i32::from(p.key(slot, code, KeyFlags::new(flags))))
}

/// Always 1: the event is consumed.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_route(
    p: *const ViewPool,
    cookie: u32,
    code: u32,
    flags: u32,
) -> i32 {
    if let Some(p) = pool(p) {
        p.route(SlotCookie::from_raw(cookie), code, KeyFlags::new(flags));
    }
    1
}

/// 1 when the turn is used.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_encoder(
    p: *const ViewPool,
    slot: u32,
    encoder: u32,
    delta: i32,
    coarse: u32,
) -> i32 {
    pool(p).map_or(0, |p| i32::from(p.encoder(slot, encoder, delta, coarse)))
}

/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_gone(p: *const ViewPool, slot: u32) {
    if let Some(p) = pool(p) {
        p.gone(slot);
    }
}

/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_poll(p: *const ViewPool, now: u32, per_s: u32) {
    if let Some(p) = pool(p) {
        p.poll(now, per_s);
    }
}

/// 1 when the view of `slot` is an overlay.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_is_overlay(p: *const ViewPool, slot: u32) -> i32 {
    pool(p).map_or(0, |p| i32::from(p.is_overlay(slot)))
}

/// How many views are not free.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_used(p: *const ViewPool) -> u32 {
    pool(p).map_or(0, ViewPool::used)
}
