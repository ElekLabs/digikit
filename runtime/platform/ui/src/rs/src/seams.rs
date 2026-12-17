//! The C ABI of `view_pool.h`: the same file on the device (crate `dkrt-ui`) and in the host test (`host/src/views_pool.rs`, through `#[path]`). Each takes the opaque pool (`ui_views *`); a null pool, and a pool that was never initialised, do nothing.

use core::ffi::c_void;
use dkrt_input_keys::KeyFlags;
use dkrt_ui_views::{InputFn, KeyDefer, SlotCookie, ViewDesc, ViewFirmware, ViewHandle, ViewPool};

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

/// The handle of the new view (never 0), or 0.
///
/// # Safety
/// As [`pool`]; `desc` is null or a readable `dk_ui_view_desc`.
#[no_mangle]
pub unsafe extern "C" fn ui_views_open(
    p: *const ViewPool,
    owner: usize,
    desc: *const ViewDesc,
) -> usize {
    match pool(p) {
        Some(p) => p
            .open(owner, desc.as_ref().copied())
            .map_or(0, ViewHandle::raw),
        None => 0,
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

/// How many views were closed.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_close_owner(p: *const ViewPool, owner: usize) -> u32 {
    pool(p).map_or(0, |p| p.close_owner(owner))
}

/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_set_input(
    p: *const ViewPool,
    handle: usize,
    input: Option<InputFn>,
) {
    if let Some(p) = pool(p) {
        p.set_input(ViewHandle::from_raw(handle), input);
    }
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
pub unsafe extern "C" fn ui_views_poll(p: *const ViewPool) {
    if let Some(p) = pool(p) {
        p.poll();
    }
}

/// How many views are not free.
///
/// # Safety
/// As [`pool`].
#[no_mangle]
pub unsafe extern "C" fn ui_views_used(p: *const ViewPool) -> u32 {
    pool(p).map_or(0, ViewPool::used)
}
