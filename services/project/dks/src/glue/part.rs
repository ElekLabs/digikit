//! The record part's side of the file: the exports a service calls (`dk_project_part_*`), and the tick that fires the part's calls.
//!
//! The calls to the part are fired here, outside the owner's borrow: the owner hands out one due call (`take_part_call`), the borrow ends, the callback runs as its module (it may call
//! the exports below, which borrow the owner again), and the owner is told how it ended (`part_fired`).
use crate::DK_SVC_OWNER;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_sdk::{E_BUSY, E_CONTEXT, E_FORMAT, E_RANGE};
use dkrt_svc_rt::ImportCore;

/// The function of a part (`project_part_fn`).
type PartFn = unsafe extern "C" fn(*mut u8, u32);

/// A tag of the part: a byte (the file's sections are tags of one byte).
fn tag_of(tag: u32) -> Option<u8> {
    u8::try_from(tag).ok()
}

/// `dk_project_part_register` (export of the file): the calling service's part, taken as that service's own callback (`ModuleCallback::capture`).
///
/// # Safety
/// `f` is code of the module that runs now (the caller's own callback); `arg` is passed back to it as it is.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_project_part_register(
    tag: u32,
    f: Option<PartFn>,
    arg: *mut u8,
) -> i32 {
    let Some(f) = f else { return E_FORMAT };
    let Some(tag) = tag_of(tag) else {
        return E_RANGE;
    };
    // SAFETY: the module that runs now gives its own function.
    let Some(callback) = ModuleCallback::capture(&ImportCore, f, arg) else {
        return E_CONTEXT;
    };
    DK_SVC_OWNER
        .with(|p| p.part_register(tag, callback))
        .unwrap_or(E_BUSY)
}

/// `dk_project_part_unregister` (export of the file).
///
/// # Safety
/// Takes no pointer.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_project_part_unregister(tag: u32) -> i32 {
    let Some(tag) = tag_of(tag) else {
        return dkrt_sdk::E_NOT_FOUND;
    };
    DK_SVC_OWNER
        .with(|p| p.part_unregister(tag))
        .unwrap_or(dkrt_sdk::E_NOT_FOUND)
}

/// `dk_project_part_reserve` (export of the file).
///
/// # Safety
/// Takes no pointer.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_project_part_reserve(tag: u32, bytes: u32) -> i32 {
    let Some(tag) = tag_of(tag) else {
        return dkrt_sdk::E_NOT_FOUND;
    };
    DK_SVC_OWNER
        .with(|p| p.part_reserve(tag, bytes))
        .unwrap_or(dkrt_sdk::E_NOT_FOUND)
}

/// `dk_project_part_bytes` (export of the file): the count of the part's bytes, and where they are in `*out`.
///
/// # Safety
/// `out` is null or a writable pointer slot (it may be unaligned).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_project_part_bytes(tag: u32, out: *mut *const u8) -> i32 {
    let Some(tag) = tag_of(tag) else {
        return dkrt_sdk::E_NOT_FOUND;
    };
    if out.is_null() {
        return E_RANGE;
    }
    DK_SVC_OWNER
        .with(|p| match p.part_bytes(tag) {
            Ok(bytes) => {
                if !bytes.is_empty() {
                    out.write_unaligned(bytes.as_ptr());
                }
                bytes.len() as i32
            }
            Err(status) => status,
        })
        .unwrap_or(dkrt_sdk::E_NOT_FOUND)
}

/// `dk_project_part_splice` (export of the file): the window of the part's bytes after the replacement, in `*out`.
///
/// # Safety
/// `out` is null or a writable pointer slot (it may be unaligned).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_project_part_splice(
    tag: u32,
    at: u32,
    remove: u32,
    insert: u32,
    out: *mut *mut u8,
) -> i32 {
    let Some(tag) = tag_of(tag) else {
        return dkrt_sdk::E_NOT_FOUND;
    };
    if out.is_null() {
        return E_RANGE;
    }
    DK_SVC_OWNER
        .with(
            |p| match p.part_splice(tag, at as usize, remove as usize, insert as usize) {
                Ok(window) => {
                    out.write_unaligned(window.as_mut_ptr());
                    0
                }
                Err(status) => status,
            },
        )
        .unwrap_or(dkrt_sdk::E_NOT_FOUND)
}

/// The file's tick (once per UI pass, before the service's own pass): fire the calls that are due to the part, each outside the owner's borrow.
///
/// # Safety
/// The runtime calls it in the UI task with the module context.
pub unsafe extern "C" fn tick(_: *mut u8) {
    loop {
        let Some(Some(call)) = DK_SVC_OWNER.with(|p| p.take_part_call()) else {
            return;
        };
        let status = call.fire(&ImportCore);
        let _ = DK_SVC_OWNER.with(|p| p.part_fired(&call, status));
    }
}
