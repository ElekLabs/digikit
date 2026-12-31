//! [`Fw`]: the firmware as the file reads it. The externs are aliases of `[object.externs]` of `module.toml`; the loader resolves them from the port file.
use crate::device::DeviceKnobs;
use dkrt_svc_device_knobs::{Host, KnobFacts};
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_device_knob_rows::StockRow;

#[cfg(target_arch = "m68k")]
extern "C" {
    fn device_knobs_project() -> u32;
    fn device_knobs_active_kit(project: u32) -> u32;
    fn device_knobs_track_sound(kit: u32, track: u32) -> u32;
}

/// The data block of the project, in which its kits lie: `*(project + 0x10)` (finding 236).
const PROJECT_DATA: u32 = 0x10;
/// The Sound's record in the Sound value object of a track.
const SOUND_RECORD: u32 = 0x10;

/// The project and its active kit, the one whose Sound objects the knobs are; `None` before there is one.
fn active_kit() -> Option<(u32, u32)> {
    #[cfg(target_arch = "m68k")]
    // SAFETY: the stock getters of the project and its kit; the kit only of a project
    unsafe {
        let project = device_knobs_project();
        if project == 0 {
            return None;
        }
        let kit = device_knobs_active_kit(project);
        (kit != 0).then_some((project, kit))
    }
    #[cfg(not(target_arch = "m68k"))]
    None
}

/// The word at `at`.
///
/// # Safety
/// `at` is a word of the firmware's.
unsafe fn word(at: u32) -> u32 {
    // SAFETY: the caller's
    unsafe { core::ptr::read_volatile(DevAddr::new(at).ptr::<u32>()) }
}

#[derive(Default)]
pub struct Fw;

/// The service's owner over this file's firmware.
pub type Owner = dkrt_svc_device_knobs::StockKnobs<Fw>;

impl Host for Fw {
    fn facts(id: u32) -> Option<KnobFacts> {
        DeviceKnobs::of(id).map(|d| d.facts)
    }

    fn row<C: CoreApi>(&self, core: &C, code: u32) -> Option<&StockRow> {
        // SAFETY: the UI task; `core` is the bound core API
        unsafe { dkrt_svc_device_knob_rows::row_of(core, code) }
    }

    fn text(&self, address: u32, out: &mut [u8]) -> usize {
        let mut n = 0;
        while n < out.len() && address != 0 {
            // SAFETY: a text of the firmware's image, which ends with NUL; no byte past the NUL is read
            let byte =
                unsafe { core::ptr::read_volatile(DevAddr::new(address + n as u32).ptr::<u8>()) };
            if byte == 0 {
                break;
            }
            out[n] = byte;
            n += 1;
        }
        n
    }

    fn filter_of(&self, device: u32, track: u32) -> Option<u8> {
        let device = DeviceKnobs::of(device)?;
        let (_, kit) = active_kit()?;
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock accessor of the kit's Sound object of a track, and the record it holds
        unsafe {
            let sound = device_knobs_track_sound(kit, track);
            let record = word(sound + SOUND_RECORD);
            let at = record + device.filter_type_off;
            let kind = core::ptr::read_volatile(DevAddr::new(at).ptr::<i8>());
            u8::try_from(kind).ok()
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = (device, kit, track);
            None
        }
    }

    fn live_kit(&self) -> u32 {
        // where the kit lies in the project's data: the same for one kit after a restart
        // SAFETY: a word of the project's object
        active_kit().map_or(0, |(project, kit)| {
            kit.wrapping_sub(unsafe { word(project + PROJECT_DATA) })
        })
    }
}
