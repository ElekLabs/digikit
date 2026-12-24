//! `FirmwareTrigs`: the trigs of a track as the service file reads and changes them (`PatternTrigs`).
//!
//! Reading is the flag words of the record the track plays (`pattern::live::trigs`, a byte at a time). Changing goes through the firmware's per-step setters (`cf.pattern.fn.set_trig` and `mute_trig`, finding 213
//! section 3), which take the track's `Track` object: the project singleton, its selected pattern (`cf.pattern.fn.current_pattern`) and the track of that (`cf.pattern.fn.pattern_track`). The object's data pointer (`Value<track_t>`, +0x10,
//! the same on all three devices) is the pattern record the setters write. It is compared with the record the tick reads for the track ([`FirmwareTrigs::target`]) once, before an edit makes its first call, and the same object goes to every call, so a Track object of a pattern that
//! does not play is never written and an edit never spans two patterns. The externs are the aliases of `[object.externs]` in `module.toml`; the calls run in the UI task. A host build has no firmware: it reads and writes nothing (`E_NOT_FOUND`).
use dkrt_sdk::E_NOT_FOUND;
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_sequencer::{PatternTrigs, TrackTrigs};

pub struct FirmwareTrigs;

#[cfg(target_arch = "m68k")]
mod calls {
    use crate::device_tracks::DeviceTracks;
    use dkrt_sdk::{E_BUSY, E_RANGE};
    use dkrt_svc_rt::dkrt_abi::provider::Status;
    use dkrt_svc_sequencer::same_record;
    use dkrt_svc_sequencer::{TrackTrigs, TracksFacet};

    extern "C" {
        fn seq_edit_project() -> u32;
        fn seq_current_pattern(project: u32) -> u32;
        fn seq_pattern_track(pattern: u32, track: i32) -> u32;
        fn seq_set_trig(track: u32, step: i32, on: u32);
        fn seq_mute_trig(track: u32, step: i32, mute: u32);
    }

    /// Where a Track object keeps its data pointer (`Value<track_t>::get`, `move.l (0x10,A0),D0`, read on DT2 1.17, DN2 1.12 and ST 1.42).
    const DATA_AT: usize = 0x10;

    /// The Track object of `track` in the selected pattern, or `E_BUSY` while the project is not there.
    fn object(track: u32) -> Result<u32, Status> {
        if track >= DeviceTracks::count() {
            return Err(E_RANGE);
        }
        // SAFETY: the port resolves the symbols to the firmware's accessors: the project singleton getter (no argument), and two pure accessors of the selected pattern and of its track object
        let project = unsafe { seq_edit_project() };
        if project == 0 {
            return Err(E_BUSY);
        }
        // SAFETY: as above; the pattern is the project's own storage
        Ok(unsafe { seq_pattern_track(seq_current_pattern(project), track as i32) })
    }

    /// The Track object of the selected pattern, if it is the record the tick reads for `track` now (a queued switch or a chain makes them differ: `E_BUSY`, nothing is written).
    /// The trigs come from that same record: the pattern is resolved once.
    pub(super) fn target(track: u32) -> Result<(u32, TrackTrigs), Status> {
        let object = object(track)?;
        let pattern = crate::firmware::pattern::live::pattern(track)?;
        // SAFETY: the Track object is part of the project (an aligned word at +0x10 of it)
        let data =
            unsafe { core::ptr::read_volatile((object as usize + DATA_AT) as *const u32) } as usize;
        same_record(
            data,
            crate::firmware::pattern::live::record_in(pattern, track)?,
        )?;
        Ok((
            object,
            crate::firmware::pattern::live::trigs_in(pattern, track)?,
        ))
    }

    // SAFETY of the three: `target` said this object is the playing pattern's, and the edit passes the same object to each call; the setter ignores a step it does not hold
    pub(super) fn set(object: u32, step: u32) {
        unsafe { seq_set_trig(object, step as i32, 1) };
    }

    pub(super) fn clear(object: u32, step: u32) {
        unsafe { seq_set_trig(object, step as i32, 0) };
    }

    pub(super) fn mute(object: u32, step: u32) {
        unsafe { seq_mute_trig(object, step as i32, 1) };
    }
}

impl PatternTrigs for FirmwareTrigs {
    /// The firmware's Track object (an address), taken once per edit.
    type Target = u32;

    #[cfg(target_arch = "m68k")]
    fn read(track: u32) -> Result<TrackTrigs, Status> {
        crate::firmware::pattern::live::trigs(track)
    }

    #[cfg(target_arch = "m68k")]
    fn target(track: u32) -> Result<(u32, TrackTrigs), Status> {
        calls::target(track)
    }

    #[cfg(target_arch = "m68k")]
    fn set(object: u32, step: u32) {
        calls::set(object, step);
    }

    #[cfg(target_arch = "m68k")]
    fn clear(object: u32, step: u32) {
        calls::clear(object, step);
    }

    #[cfg(target_arch = "m68k")]
    fn mute(object: u32, step: u32) {
        calls::mute(object, step);
    }

    #[cfg(not(target_arch = "m68k"))]
    fn read(_track: u32) -> Result<TrackTrigs, Status> {
        Err(E_NOT_FOUND)
    }

    #[cfg(not(target_arch = "m68k"))]
    fn target(_track: u32) -> Result<(u32, TrackTrigs), Status> {
        Err(E_NOT_FOUND)
    }

    #[cfg(not(target_arch = "m68k"))]
    fn set(_object: u32, _step: u32) {}

    #[cfg(not(target_arch = "m68k"))]
    fn clear(_object: u32, _step: u32) {}

    #[cfg(not(target_arch = "m68k"))]
    fn mute(_object: u32, _step: u32) {}
}
