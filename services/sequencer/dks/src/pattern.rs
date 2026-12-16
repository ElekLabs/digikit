//! `FirmwarePattern`: the fields of the firmware's live pattern that give a track its length, as the service file reads them (`PatternFields`): the record once, then the four fields of that one record, a byte at a time (`Layout`).
//!
//! The pattern is the record `pattern_in_use` chooses for the track on every device: the live one (`cf.sequencer.value.pattern_ptr`) or the previous one (`previous_pattern_ptr`) while the track's flag byte (`pattern_track_flag`) is positive; the track records follow from its start, `cf.sequencer.value.track_record_size` bytes apart. The four
//! offsets (`track_length_offset`, `step_list_offset`, `pattern_length_offset`, `pattern_mode_offset`) are numbers that the port file gives as the address of an extern, as `[object.externs]` of
//! `module.toml` names them: `patchkit pack` makes each the import `dk_fw_<hash>`. A name the port marks absent for the firmware (a device whose record has no such field) resolves to 0, and the read is `E_NOT_FOUND` (as on a host build, which has no firmware); a null pointer is `E_BUSY`.
use dkrt_sdk::E_NOT_FOUND;
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_sequencer::pattern_fields::{PatternFields, TrackFields};

pub struct FirmwarePattern;

#[cfg(target_arch = "m68k")]
mod live {
    use super::*;
    use crate::device_tracks::DeviceTracks;
    use dkrt_sdk::E_RANGE;
    use dkrt_svc_sequencer::{pattern_in_use, Bytes, Layout, TracksFacet};

    extern "C" {
        static seq_pattern_ptr: u32;
        static seq_previous_pattern_ptr: u32;
        static seq_pattern_track_flag: u8;
        static seq_track_record_size: u8;
        static seq_track_length_offset: u8;
        static seq_step_list_offset: u8;
        static seq_pattern_length_offset: u8;
        static seq_pattern_mode_offset: u8;
    }

    /// The number the port file gave for an offset or size (the address of its extern), `E_NOT_FOUND` when the port marks it absent.
    fn number(symbol: *const u8) -> Result<usize, Status> {
        match core::hint::black_box(symbol as usize) {
            0 => Err(E_NOT_FOUND),
            n => Ok(n),
        }
    }

    /// The firmware's memory, a byte at a time: an odd record size puts a 16-bit field at an odd address, where a 16-bit load is not defined.
    struct Memory;

    impl Bytes for Memory {
        fn byte(addr: usize) -> u8 {
            // SAFETY: an address inside the pattern record `pattern_in_use` chose, at an offset the port's numbers give; a plain byte load
            unsafe { core::ptr::read_volatile(addr as *const u8) }
        }
    }

    pub(super) fn read(track: u32) -> Result<TrackFields, Status> {
        let layout = Layout::new(
            number(core::ptr::addr_of!(seq_track_record_size))?,
            number(core::ptr::addr_of!(seq_track_length_offset))?,
            number(core::ptr::addr_of!(seq_step_list_offset))?,
            number(core::ptr::addr_of!(seq_pattern_length_offset))?,
            number(core::ptr::addr_of!(seq_pattern_mode_offset))?,
        );
        if track >= DeviceTracks::count() {
            return Err(E_RANGE);
        }
        let live = number(core::ptr::addr_of!(seq_pattern_ptr).cast())?;
        let previous = number(core::ptr::addr_of!(seq_previous_pattern_ptr).cast())?;
        let flags = number(core::ptr::addr_of!(seq_pattern_track_flag))?;
        // SAFETY: addresses the port resolved: two pointer variables (aligned words) and the flag table (one byte a track; the track is checked against the device's count above)
        let (live, previous, flag) = unsafe {
            (
                core::ptr::read_volatile(live as *const u32) as usize,
                core::ptr::read_volatile(previous as *const u32) as usize,
                core::ptr::read_volatile((flags + track as usize) as *const i8),
            )
        };
        // The three are separate loads and the tick interrupt may switch patterns between them. A mismatch gives one answer from the other record at most, until the next pass's publish
        // (`shape_mask`) asks again; it is not retried here.
        // The record is chosen once, and the four fields come from it.
        let pattern = pattern_in_use(flag, live, previous)?;
        Ok(layout.fields::<Memory>(pattern, track))
    }
}

impl PatternFields for FirmwarePattern {
    #[cfg(target_arch = "m68k")]
    fn read(track: u32) -> Result<TrackFields, Status> {
        live::read(track)
    }

    /// A host build has no firmware: as a port without the values.
    #[cfg(not(target_arch = "m68k"))]
    fn read(_track: u32) -> Result<TrackFields, Status> {
        Err(E_NOT_FOUND)
    }
}
