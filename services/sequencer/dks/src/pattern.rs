//! `FirmwarePattern`: the fields of the firmware's live pattern that give a track its length, as the service file reads them (`PatternFields`): the pointer once, then the four fields of that one record.
//!
//! The pattern is the record the pointer variable `cf.sequencer.value.pattern_ptr` holds; the track records follow from its start, `cf.sequencer.value.track_record_size` bytes apart. The four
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
    use dkrt_sdk::{E_BUSY, E_RANGE};
    use dkrt_svc_sequencer::TracksFacet;

    extern "C" {
        static seq_pattern_ptr: u32;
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

    pub(super) fn read(track: u32) -> Result<TrackFields, Status> {
        let pointer = number(core::ptr::addr_of!(seq_pattern_ptr).cast())?;
        let size = number(core::ptr::addr_of!(seq_track_record_size))?;
        let track_length = number(core::ptr::addr_of!(seq_track_length_offset))?;
        let step_list = number(core::ptr::addr_of!(seq_step_list_offset))?;
        let pattern_length = number(core::ptr::addr_of!(seq_pattern_length_offset))?;
        let mode = number(core::ptr::addr_of!(seq_pattern_mode_offset))?;
        if track >= DeviceTracks::count() {
            return Err(E_RANGE);
        }
        // SAFETY: only an address the port resolved is read: the firmware's pattern pointer variable, one aligned word. It is read once: the fields below come from this one record.
        let pattern = match unsafe { core::ptr::read_volatile(pointer as *const u32) } {
            0 => return Err(E_BUSY),
            p => p as usize,
        };
        let record = pattern + track as usize * size;
        // SAFETY: fields of the live pattern's header and of the track's record at the offsets the port resolved (plain loads); the widths are the ones the firmware's wrap test loads
        unsafe {
            Ok(TrackFields {
                mode: core::ptr::read_volatile((pattern + mode) as *const u8),
                pattern_length: core::ptr::read_volatile((pattern + pattern_length) as *const i16),
                track_length: core::ptr::read_volatile((record + track_length) as *const i16),
                step_list: core::ptr::read_volatile((record + step_list) as *const u8),
            })
        }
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
