//! What the firmware gives the parameter store, through the resident table. A function the device does not have is `None` there: a value of it is "not available".
use crate::package::resident;
use dkrt_abi::parameter::{RowCode, Track};
use dkrt_abi::provider::Status;
use dkrt_parameters::{ParameterFirmware, Screen};
use dkrt_sdk::proto::E_SET_NO_PROJECT;
use dkrt_sdk::E_MISSING;

/// The vtable slot of a parameter object that reads a value: `i32 (object, code)`, as the stock page reads it.
#[cfg(target_arch = "m68k")]
const VT_OBJECT_VALUE: usize = 0x28;

/// The firmware of the device.
pub(super) struct Firmware;

impl ParameterFirmware for Firmware {
    fn object_of(&self, code: RowCode, track: Track) -> Result<usize, Status> {
        let fns = resident::parameters::fns();
        // the setter too: a value that could be read and not written is not offered
        let (Some(project), Some(object_of), Some(_)) = (fns.project, fns.object_of, fns.set_value)
        else {
            return Err(E_MISSING);
        };
        if fns.key_down.is_none() {
            return Err(E_MISSING);
        }
        // SAFETY: the project singleton, a read
        let project = unsafe { project() };
        // the object function reads through the project: it is not called before there is one
        if project == 0 {
            return Err(E_SET_NO_PROJECT);
        }
        // SAFETY: the stock function the pages reach their objects by; the caller admitted the track
        let object = unsafe {
            let project = dkrt_abi::dev_addr::DevAddr::new(project).ptr::<u8>();
            object_of(project, code.0, track.0)
        };
        Ok(dkrt_abi::dev_addr::DevAddr::of_abi_addr(object).get() as usize)
    }

    fn value(&self, object: usize, code: RowCode) -> i32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: `object` came from `object_of`: its first word is its vtable
        unsafe {
            let vtable = core::ptr::read_volatile(object as *const u32) as usize;
            let slot = core::ptr::read_volatile((vtable + VT_OBJECT_VALUE) as *const u32);
            let read: unsafe extern "C" fn(usize, u32) -> i32 = dkrt_abi::dev_fn!(slot);
            read(object, code.0)
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            // a host has no parameter object
            let _ = (object, code);
            0
        }
    }

    fn set_value(&self, object: usize, code: RowCode, raw: i32, track: Track, switches: [u32; 3]) {
        let [record_lock, send_midi, tell_page] = switches;
        if let Some(set_value) = resident::parameters::fns().set_value {
            // SAFETY: `object` came from `object_of` for this code and track
            unsafe {
                set_value(
                    object as *const u8,
                    code.0,
                    raw,
                    track.0,
                    record_lock,
                    send_midi,
                    tell_page,
                );
            }
        }
    }
}

impl Screen for Firmware {
    /// Invalidate the view on top: it and what it holds are drawn at the next paint, and read their values again.
    fn redraw(&self) {
        let Some(invalidate) = resident::parameters::fns().invalidate else {
            return;
        };
        let top = resident::imports::rows().dk_debug_top_view;
        if top.is_null() {
            return;
        }
        #[cfg(target_arch = "m68k")]
        // SAFETY: the UI task calls it; the top view is read now and invalidated before anything else runs
        unsafe {
            use dkrt_abi::dev_addr::DevAddr;
            let top: dkrt_sdk::api::DkDebugTopViewFn =
                dkrt_abi::dev_fn!(DevAddr::of_abi_addr(top).get());
            let mut view = [0u32; 2];
            if top(view.as_mut_ptr()) == 0 && view[0] != 0 {
                invalidate(DevAddr::new(view[0]).ptr());
            }
        }
        #[cfg(not(target_arch = "m68k"))]
        let _ = invalidate;
    }
}

/// Is a mode key (TRK, FUNC, PAGE) held now? A device without the key state holds none; its values are not available then (`object_of`).
pub(super) fn mode_key_held() -> bool {
    let Some(key_down) = resident::parameters::fns().key_down else {
        return false;
    };
    use crate::package::core_api::REAL_CORE;
    use dkrt_abi::core_api::CoreApi;
    dkrt_abi::parameter::mode_key_held(REAL_CORE.device_id(), |key| {
        // SAFETY: the stock key state, a read
        unsafe { key_down(key) != 0 }
    })
}
