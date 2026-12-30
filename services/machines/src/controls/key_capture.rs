//! core/input's key capture as the machines service reads it: whether FUNC is down when an encoder turns on a native page. The firmware's encoder event has no FUNC bit, so the page
//! path asks the capture's table (`input_keys_info`, version 2 or newer), as core/ui does for the views it hosts. A table that is missing or too old is logged once (`KEY_CAPTURE_ABSENT`)
//! and answers "not held".
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use dkheader::name_hash;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;
use dkrt_sdk::logk;

/// The words of core/input's table that are read, in the order of `runtime/platform/input/src/rs/src/keys_info.rs`.
const W_MAGIC: usize = 0;
const W_VERSION: usize = 1;
const W_CAPTURE: usize = 9;
const W_CAPTURE_LEN: usize = 10;
const MAGIC: u32 = 0x4b45_5953; // 'KEYS'
const NEEDED_VERSION: u32 = 2;
/// `reader` of `KEY_CAPTURE_ABSENT`: this service.
const READER: u32 = 2;

/// Has the absence been logged (this boot). One writer, the UI task: a plain word (the ColdFire has no atomic exchange for a `swap`); the memory of the service, found by name like `DKRT_GUARD`.
#[no_mangle]
static mut DKRT_KEY_CAPTURE_ABSENT_LOGGED: u32 = 0;

/// Forget that the absence was logged (host tests, between two cores).
#[cfg(any(test, feature = "test-support"))]
pub fn reset() {
    unsafe { write_volatile(addr_of_mut!(DKRT_KEY_CAPTURE_ABSENT_LOGGED), 0) }
}

/// Is the FUNC key down now, by the capture table: one receiver word per panel code, 0 while the key is up. False for a device without a FUNC key, and, logged once, without the table.
///
/// # Safety
/// `core` serves the image's tables; the table's capture pointer names the capture words of core/input.
pub unsafe fn func_held<C: CoreApi>(core: &C) -> bool {
    let t = core.info(name_hash("input_keys_info"));
    let version = if t.is_null() || iw(t, W_MAGIC) != MAGIC {
        0
    } else {
        iw(t, W_VERSION)
    };
    if version < NEEDED_VERSION {
        if read_volatile(addr_of_mut!(DKRT_KEY_CAPTURE_ABSENT_LOGGED)) == 0 {
            write_volatile(addr_of_mut!(DKRT_KEY_CAPTURE_ABSENT_LOGGED), 1);
            core.log(
                logk::KEY_CAPTURE_ABSENT,
                logk::F_KEEP,
                [READER, version, 0, 0, 0],
            );
        }
        return false;
    }
    let Some(profile) = crate::device::device_profile::profile(core) else {
        return false;
    };
    let code = profile.key_code(dkrt_sdk::keys::FUNC);
    if code == 0 || code >= iw(t, W_CAPTURE_LEN) {
        return false;
    }
    core.rd(iw(t, W_CAPTURE) + 4 * code) != 0
}
