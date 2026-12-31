//! [`Fw`]: the firmware as the file reads it. The externs are aliases of `[object.externs]` of `module.toml`; the loader resolves them from the port file.
use crate::device::DeviceKnobs;
use core::cell::Cell;
use dkrt_svc_knobs::{Host, KnobFacts};
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_stock_knob::StockRow;

#[cfg(target_arch = "m68k")]
extern "C" {
    fn knobs_current_pattern(project: u32) -> u32;
}

/// The device id is kept from the question of the facts: the other questions need the entry again.
#[derive(Default)]
pub struct Fw {
    device: Cell<u32>,
}

/// The service's owner over this file's firmware.
pub type Owner = dkrt_svc_knobs::StockKnobs<Fw>;

impl Host for Fw {
    fn facts(id: u32) -> Option<KnobFacts> {
        DeviceKnobs::of(id).map(|d| d.facts)
    }

    fn row<C: CoreApi>(&self, core: &C, code: u32) -> Option<&StockRow> {
        self.device.set(core.device_id());
        // SAFETY: the UI task; `core` is the bound core API
        unsafe { dkrt_svc_stock_knob::row_of(core, code) }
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

    fn filter_of(&self, track: u32) -> Option<u8> {
        let device = DeviceKnobs::of(self.device.get())?;
        if device.kit_ptr == 0 {
            return None;
        }
        // SAFETY: the firmware's pointer to the live kit, a word in SRAM; its Sound objects lie at the device file's offsets
        unsafe {
            let kit = core::ptr::read_volatile(DevAddr::new(device.kit_ptr).ptr::<u32>());
            if kit == 0 {
                return None;
            }
            let at = kit + device.sound_off + device.sound_stride * track + device.filter_type_off;
            let kind = core::ptr::read_volatile(DevAddr::new(at).ptr::<i8>());
            u8::try_from(kind).ok()
        }
    }

    fn live_kit(&self) -> u32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock getter; with project 0 it reads the selected index and returns the pattern's offset
        unsafe {
            knobs_current_pattern(0)
        }
        #[cfg(not(target_arch = "m68k"))]
        0
    }
}
