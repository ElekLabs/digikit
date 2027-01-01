//! The export `dk_project_setting_put`.
use crate::DK_SVC_OWNER;
use dkrt_sdk::proto::{E_SET_KEY, E_SET_VALUE};
use dkrt_sdk::settings::{KEY_MAX, VALUE_MAX};
use dkrt_sdk::E_BUSY;
use dkrt_svc_rt::dkrt_abi::mem::cstr_len;
use dkrt_svc_rt::ImportCore;

/// `dk_project_setting_put` (export of the file): `value` (`len` bytes) under `key` (NUL-terminated) of the module that runs, in the current project.
///
/// # Safety
/// `key` is NULL or NUL-terminated; `value` has `len` bytes.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_project_setting_put(key: *const u8, value: *const u8, len: u32) -> i32 {
    if key.is_null() {
        return E_SET_KEY;
    }
    if len as usize > VALUE_MAX || (value.is_null() && len != 0) {
        return E_SET_VALUE;
    }
    // SAFETY: the caller's text and bytes
    let (key, value) = unsafe {
        let key = core::slice::from_raw_parts(key, cstr_len(key, KEY_MAX));
        let value = match len {
            0 => &[],
            _ => core::slice::from_raw_parts(value, len as usize),
        };
        (key, value)
    };
    DK_SVC_OWNER
        .with(|p| p.module_setting_put(&ImportCore, key, value))
        .unwrap_or(E_BUSY)
}
