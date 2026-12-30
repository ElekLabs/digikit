//! [`Panel`] over the firmware: what LEARN reads of the device's front. The externs are aliases of `[object.externs]` of `module.toml` and imports of the runtime.
use crate::device::DevicePanel;
use crate::firmware::Fw;
#[cfg(target_arch = "m68k")]
#[cfg(target_arch = "m68k")]
use dkfw::view::ParameterPageView;
use dkrt_svc_midi::held_keys::KeyIds;
use dkrt_svc_midi::panel::Panel;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
#[cfg(target_arch = "m68k")]
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
#[cfg(target_arch = "m68k")]
use dkrt_view_stack::{view_under, DdrWords};

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_time_blocks() -> u32;
    fn midi_brain() -> u32;
    /// The vtables of `HelpBubbleView` and `ParameterPageView`.
    static midi_cover_vptr: u8;
    static midi_page_vptr: u8;
    fn midi_view_track(track_ref: u32) -> u32;
    fn midi_led_pulse(id: u32, ticks: u32, value: u32);
}

/// The value of the pulse: the palette entry that lights NO (finding 247).
const LIT: u32 = 0x71;
/// The slot of a parameter page's vtable that gives the code of a knob (finding 250).
#[cfg(target_arch = "m68k")]
const VT_CODE: usize = 47;

impl Panel for Fw {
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

    #[inline(never)]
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
            let view = view_under(brain, &words, cover, page);
            (view != 0).then_some(view as usize)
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
                (page + core::mem::offset_of!(ParameterPageView, track_ref)) as *const u32,
            ))
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = page;
            0
        }
    }

    fn page_number(&self, page: usize) -> u32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: as above; the view's vector of page numbers holds its index
        unsafe {
            let at = |off: usize| core::ptr::read_volatile((page + off) as *const u32);
            let numbers = at(core::mem::offset_of!(ParameterPageView, pages_begin)) as *const u32;
            let index = at(core::mem::offset_of!(ParameterPageView, page_index));
            core::ptr::read_volatile(numbers.add(index as usize))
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
