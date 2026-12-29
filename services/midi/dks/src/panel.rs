//! [`Panel`] over the firmware: what LEARN reads of the device's front. The externs are aliases of `[object.externs]` of `module.toml` and imports of the runtime.
use crate::device::DevicePanel;
use crate::firmware::{Fw, WORD};
use crate::hooks::dk_midi_key;
use dkrt_svc_midi::control_word::ControlWord;
use dkrt_svc_midi::learn::KeyIds;
#[cfg(target_arch = "m68k")]
use dkrt_svc_midi::open_page::{derives, open_page};
use dkrt_svc_midi::panel::{Panel, LABEL_BYTES};
use dkrt_svc_rt::dkrt_abi::binding::TargetId;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
#[cfg(target_arch = "m68k")]
use dkrt_svc_rt::dkrt_abi::parameter::ParameterInfo;
use dkrt_svc_rt::dkrt_abi::provider::Status;
#[cfg(target_arch = "m68k")]
use dkrt_view_stack::{views, DdrWords, Words};

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_time_blocks() -> u32;
    fn dk_param_next(p: *mut TargetId) -> i32;
    fn dk_param_info(p: TargetId, out: *mut ParameterInfo) -> i32;
    fn midi_brain() -> u32;
    /// The vtables of `HelpBubbleView` and `ParameterPageView`.
    static midi_cover_vptr: u8;
    static midi_page_vptr: u8;
    fn midi_view_track(track_ref: u32) -> u32;
    fn midi_led_pulse(id: u32, ticks: u32, value: u32);
}

/// The value of the pulse: the palette entry that lights NO (finding 247).
const LIT: u32 = 0x71;
/// A parameter page: the word of its track reference, and the slot of its vtable that gives the code of a knob (finding 250).
#[cfg(target_arch = "m68k")]
const VIEW_TRACK_REF: usize = 0x74;
#[cfg(target_arch = "m68k")]
const VT_CODE: usize = 47;

impl Panel for Fw {
    fn word(&self) -> &'static ControlWord {
        &WORD
    }

    fn now(&self) -> u32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: reads one word
        unsafe {
            dk_time_blocks()
        }
        #[cfg(not(target_arch = "m68k"))]
        0
    }

    fn keys<C: CoreApi>(&self, core: &C) -> Option<KeyIds> {
        DevicePanel::of(core.device_id()).map(|d| KeyIds {
            first_push: d.first_push,
            no: d.no_key,
        })
    }

    fn key_routine(&self) -> u32 {
        DevAddr::of_code(dk_midi_key as *const ()).get()
    }

    fn open_page<C: CoreApi>(&self, core: &C) -> Option<usize> {
        #[cfg(target_arch = "m68k")]
        {
            let device = DevicePanel::of(core.device_id())?;
            let words = DdrWords::new(device.ddr_base, device.ddr_bytes);
            // SAFETY: a getter of the firmware's Brain, in the UI task
            let brain = unsafe { midi_brain() };
            // SAFETY: the vtables of two stock classes, resolved by the port file
            let (cover, page) = unsafe {
                (
                    DevAddr::of_static(&midi_cover_vptr).get(),
                    DevAddr::of_static(&midi_page_vptr).get(),
                )
            };
            let stack = views(brain, &words).map(|v| (v.view(), v.class()));
            open_page(stack, cover, |class| {
                derives(class, page, |a| words.word(a))
            })
            .map(|view| view as usize)
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = core;
            None
        }
    }

    fn page_track(&self, page: usize) -> u32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: `page` is a parameter page view that `open_page` gave in this call
        unsafe {
            midi_view_track(core::ptr::read_volatile(
                (page + VIEW_TRACK_REF) as *const u32,
            ))
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = page;
            0
        }
    }

    fn page_code(&self, page: usize, knob: u32) -> u32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: as above; the slot of the page's vtable is its code of knob `knob`
        unsafe {
            let vtable = core::ptr::read_volatile(page as *const *const u32);
            let code: unsafe extern "C" fn(usize, u32) -> u32 =
                dkrt_svc_rt::dkrt_abi::dev_fn!(vtable.add(VT_CODE).read_volatile());
            code(page, knob)
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = (page, knob);
            0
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

    fn parameter_label(&self, p: TargetId, out: &mut [u8; LABEL_BYTES]) -> Result<(), Status> {
        #[cfg(target_arch = "m68k")]
        {
            let mut info = ParameterInfo::EMPTY;
            // SAFETY: the UI task; `info` is writable
            let status = unsafe { dk_param_info(p, &mut info) };
            if status != 0 {
                return Err(status);
            }
            *out = info.label;
            Ok(())
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = (p, out);
            Err(dkrt_sdk::E_NOT_FOUND)
        }
    }

    fn light<C: CoreApi>(&self, core: &C, ticks: u32) {
        let Some(led) = DevicePanel::of(core.device_id())
            .map(|d| d.no_led)
            .filter(|&led| led != 0)
        else {
            return;
        };
        #[cfg(target_arch = "m68k")]
        // SAFETY: the firmware's pulse of one panel LED, from the UI task
        unsafe {
            midi_led_pulse(led, ticks, LIT)
        }
        #[cfg(not(target_arch = "m68k"))]
        let _ = (led, ticks, LIT);
    }
}
