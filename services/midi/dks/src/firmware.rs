//! [`Fw`]: the firmware as the file calls it, and the two statics that the MIDI task and the UI task share. The externs are aliases of `[object.externs]` of
//! `module.toml`; the loader resolves them from the port file.
use crate::hooks::dk_midi_key;
use dkrt_svc_midi::control_word::ControlWord;
use dkrt_svc_midi::mappings::Mappings;
use dkrt_svc_midi::source::Sources;
use dkrt_svc_midi::stock_call::{Firmware, Set, StockCall};
use dkrt_svc_midi::{Host, StockRow};
use dkrt_svc_rt::dkrt_abi::binding::TargetId;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
#[cfg(target_arch = "m68k")]
use dkrt_svc_rt::dkrt_abi::parameter::{ParameterInfo, SCOPE_MODULE};
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_rt::dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
use dkrt_svc_rt::ImportCore;

pub static MAPPINGS: Mappings = Mappings::new();
pub static CALLS: StockCall = StockCall::new();
pub static WORD: ControlWord = ControlWord::new();
pub static SOURCES: Sources = Sources::new();

#[derive(Default)]
pub struct Fw;

/// The service's owner over this file's firmware.
pub type Owner = dkrt_svc_midi::Midi<Fw>;

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_param_next(p: *mut TargetId) -> i32;
    fn dk_param_info(p: TargetId, out: *mut ParameterInfo) -> i32;
    fn midi_project() -> u32;
    fn midi_object_of(project: u32, code: u32, track: u32) -> u32;
    fn midi_receive_sound(set: u32, code: u32, raw: i32, track: u32, lock: u32);
    fn midi_receive_fx(set: u32, code: u32, raw: i32, track: u32, lock: u32);
}

/// The offset of the knob's function in a parameter set's vtable (slot 13).
#[cfg(target_arch = "m68k")]
const VT_RECEIVE: usize = 0x34;

impl Firmware for Fw {
    fn machine_of(&self, track: u32) -> i32 {
        ImportCore.track_type(track)
    }

    fn parameter_set(&self, code: u32, track: u32) -> Result<(usize, Set), Status> {
        #[cfg(target_arch = "m68k")]
        {
            // SAFETY: the project singleton, a read
            let project = unsafe { midi_project() };
            if project == 0 {
                return Err(dkrt_sdk::proto::E_SET_NO_PROJECT);
            }
            // SAFETY: the stock function the pages reach their objects by; the caller admitted the track's number
            let object = unsafe { midi_object_of(project, code, track) };
            if object != 0 {
                // SAFETY: a parameter object: its first word is its vtable
                let receive = unsafe {
                    let vtable = core::ptr::read_volatile(object as *const u32) as usize;
                    core::ptr::read_volatile((vtable + VT_RECEIVE) as *const u32)
                };
                // the slot of a Trig or MIDI set is a stub: only the two functions that set a knob are called
                if receive == DevAddr::of_code(midi_receive_sound as *const ()).get() {
                    return Ok((object as usize, Set::Sound));
                }
                if receive == DevAddr::of_code(midi_receive_fx as *const ()).get() {
                    return Ok((object as usize, Set::Fx));
                }
            }
            Err(dkrt_sdk::E_UNMAPPABLE)
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = (code, track);
            Err(dkrt_sdk::proto::E_SET_NO_PROJECT)
        }
    }

    fn receive(&self, set: Set, object: usize, code: u32, raw: i32, track: u32) {
        #[cfg(target_arch = "m68k")]
        // SAFETY: `object` came from `object_of` for this code and track, and `set` says which function its vtable holds
        unsafe {
            match set {
                Set::Sound => midi_receive_sound(object as u32, code, raw, track, 1),
                Set::Fx => midi_receive_fx(object as u32, code, raw, track, 1),
            }
        }
        #[cfg(not(target_arch = "m68k"))]
        let _ = (set, object, code, raw, track);
    }
}

impl Host for Fw {
    fn mappings(&self) -> &'static Mappings {
        &MAPPINGS
    }

    fn calls(&self) -> &'static StockCall {
        &CALLS
    }

    fn word(&self) -> &'static ControlWord {
        &WORD
    }

    fn key_routine(&self) -> u32 {
        DevAddr::of_code(dk_midi_key as *const ()).get()
    }

    fn setting(&self, p: TargetId, label: &mut [u8; ACTION_LABEL_BYTES]) -> bool {
        #[cfg(target_arch = "m68k")]
        {
            let mut info = ParameterInfo::EMPTY;
            // SAFETY: the UI task
            if unsafe { dk_param_info(p, &mut info) } != 0 || info.scope != SCOPE_MODULE {
                return false;
            }
            let mut i = 0;
            // the two labels have their own sizes: the shorter one counts, with its NUL
            while i < label.len() - 1 && i < info.label.len() {
                label[i] = info.label[i];
                i += 1;
            }
            label[i] = 0;
            true
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = (p, label);
            false
        }
    }

    fn next_parameter(&self, p: &mut TargetId) -> bool {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the UI task
        unsafe {
            dk_param_next(p) == 0
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = p;
            false
        }
    }

    fn stock_row<C: CoreApi>(&self, core: &C, code: u32) -> Option<&StockRow> {
        // SAFETY: the UI task; `core` is the bound core API
        unsafe { dkrt_svc_device_knob_rows::row_of(core, code) }
    }
}
