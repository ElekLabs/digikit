//! [`Fw`]: the firmware as the file reads it. The externs are aliases of `[object.externs]` of `module.toml`; the loader resolves them from the port file.
use crate::device::DeviceFacts;
use dkrt_svc_device_knobs::{Host, KnobFacts, Name};
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_device_knob_rows::{StockRow, StockRows};

#[cfg(target_arch = "m68k")]
extern "C" {
    fn device_knobs_project() -> u32;
    fn device_knobs_active_kit(project: u32) -> u32;
    fn device_knobs_track_sound(kit: u32, track: u32) -> u32;
    fn device_knobs_states() -> u32;
    fn device_knobs_selected_index(states: u32) -> i32;
    fn device_knobs_ui_states() -> u32;
    fn device_knobs_live_rec(ui_states: u32) -> u32;
    fn device_knobs_grid_rec(ui_states: u32) -> u32;
    fn device_knobs_key_down(key: u32) -> u32;
    fn device_knobs_value_class(code: u32) -> u32;
}

/// The data block of the project, in which its kits lie: `*(project + 0x10)` (finding 236).
const PROJECT_DATA: u32 = 0x10;
/// The Sound's record in the Sound value object of a track.
const SOUND_RECORD: u32 = 0x10;

/// The encoder's config in the record that the firmware holds of each parameter code; its first byte is set for a knob that never holds after a step
/// (finding 201).
const VALUE_CLASS_FEEL: u32 = 0x10;

/// The name in a sound's record; a kit's record begins with its own.
const SOUND_NAME: u32 = 4;
/// The record in a kit's value object, as in a sound's.
const KIT_RECORD: u32 = 0x10;

/// The record of the sound of `track` that the parameter calls read now, with the project and the active kit: the active kit's Sound object holds its address, which changes with the
/// kit that is active (the object itself stays). `None` before there is one.
fn sound_record(track: u32) -> Option<(u32, u32, u32)> {
    #[cfg(target_arch = "m68k")]
    // SAFETY: the stock getters of the project and its kit; the kit only of a project
    unsafe {
        let project = device_knobs_project();
        if project == 0 {
            return None;
        }
        let kit = device_knobs_active_kit(project);
        if kit == 0 {
            return None;
        }
        let record = word(device_knobs_track_sound(kit, track) + SOUND_RECORD);
        (record != 0).then_some((project, kit, record))
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = track;
        None
    }
}

/// The word at `at`.
///
/// # Safety
/// `at` is a word of the firmware's.
unsafe fn word(at: u32) -> u32 {
    // SAFETY: the caller's
    unsafe { core::ptr::read_volatile(DevAddr::new(at).ptr::<u32>()) }
}

/// The name at `at`.
///
/// # Safety
/// `at` is a name of a record of the firmware's.
unsafe fn name(at: u32) -> Name {
    let mut out = Name::default();
    for (i, byte) in out.iter_mut().enumerate() {
        // SAFETY: the caller's
        *byte = unsafe { core::ptr::read_volatile(DevAddr::new(at + i as u32).ptr::<u8>()) };
    }
    out
}

pub struct Fw {
    rows: StockRows,
}

/// The service's owner over this file's firmware.
pub type Owner = dkrt_svc_device_knobs::DeviceKnobs<Fw>;

impl Host for Fw {
    fn facts(id: u32) -> Option<KnobFacts> {
        DeviceFacts::of(id).map(|d| d.facts)
    }

    fn start<C: CoreApi>(core: &C) -> Fw {
        // SAFETY: `core` is the bound core API
        let rows = unsafe { StockRows::of(core) };
        Fw { rows }
    }

    fn row(&self, code: u32) -> Option<&StockRow> {
        // SAFETY: the UI task, in the running image
        unsafe { self.rows.row(code) }
    }

    fn turns_in_steps(&self, code: u32) -> Option<bool> {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock accessor of the record of a code, which clamps the code; the records are filled at boot and not written after it
        unsafe {
            let feel = word(device_knobs_value_class(code) + VALUE_CLASS_FEEL);
            (feel != 0).then(|| core::ptr::read_volatile(DevAddr::new(feel).ptr::<u8>()) == 0)
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = code;
            None
        }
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

    fn sound_names(&self, track: u32) -> Option<(Name, Name)> {
        let (_, kit, record) = sound_record(track)?;
        // SAFETY: the records of the active kit and of its track's sound
        unsafe {
            let of_kit = word(kit + KIT_RECORD);
            (of_kit != 0).then(|| (name(record + SOUND_NAME), name(of_kit)))
        }
    }

    fn filter_of(&self, device: u32, track: u32) -> Option<u8> {
        let device = DeviceFacts::of(device)?;
        let (_, _, record) = sound_record(track)?;
        // SAFETY: a byte of the sound's record
        let kind = unsafe {
            core::ptr::read_volatile(
                DevAddr::new(record + device.filter_type_off).ptr::<i8>(),
            )
        };
        u8::try_from(kind).ok()
    }

    fn pattern(&self) -> u32 {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock getter of the sequencer states and the accessor of their selected index
        let index = unsafe { device_knobs_selected_index(device_knobs_states()) };
        #[cfg(not(target_arch = "m68k"))]
        let index = 0i32;
        index.clamp(0, 127) as u32
    }

    fn live_recording(&self) -> bool {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock getter of the UI states and its predicate, which reads a byte of that object (finding 147)
        return unsafe { device_knobs_live_rec(device_knobs_ui_states()) } & 0xff != 0;
        #[cfg(not(target_arch = "m68k"))]
        false
    }

    fn grid_recording(&self) -> bool {
        #[cfg(target_arch = "m68k")]
        // SAFETY: as `live_recording`, for the grid recording predicate
        return unsafe { device_knobs_grid_rec(device_knobs_ui_states()) } & 0xff != 0;
        #[cfg(not(target_arch = "m68k"))]
        false
    }

    fn key_down(&self, id: u32) -> bool {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock key state by the firmware's key id
        return unsafe { device_knobs_key_down(id) } & 0xff != 0;
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = id;
            false
        }
    }

    fn live_kit(&self) -> u32 {
        // where the first track's record lies in the project's data: one number for each kit, the same after a restart
        // SAFETY: a word of the project's object
        sound_record(0).map_or(0, |(project, _, record)| {
            record.wrapping_sub(unsafe { word(project + PROJECT_DATA) })
        })
    }
}
