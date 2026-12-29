//! The calls a module makes (`dk_midi_*`, `<dk/platform/midi.h>`): one check for all of them, then the table.
use super::{Host, Midi};
use crate::mappings::{Mapping, Mappings, MAX_CODE, MODULE, SLOTS, STOCK};
use crate::stock_knob;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RANGE, E_UNMAPPABLE};

/// The bit of `Mapping::target` that `list` sets for a mapping whose knob is there now.
pub const LIVE: u8 = 0x80;

/// The check of the UI task: the core's lists refuse every other one.
pub fn on_ui_task<C: CoreApi>(core: &C) -> Result<(), Status> {
    core.actions(0, &mut []).map(|_| ())
}

impl<H: Host> Midi<H> {
    /// What every call checks first: the UI task, and mappings loaded and ours.
    fn open<C: CoreApi>(&mut self, core: &C) -> Result<&'static Mappings, Status> {
        on_ui_task(core)?;
        self.load(core)?;
        Ok(self.host.mappings())
    }

    /// The records of the slots from `first` on, empty ones too, at most `out.len()`; the count written.
    pub fn list<C: CoreApi>(
        &mut self,
        core: &C,
        first: u32,
        out: &mut [Mapping],
    ) -> Result<u32, Status> {
        let mappings = self.open(core)?;
        let mut slot = first as usize;
        let mut count = 0;
        for to in out {
            if slot >= SLOTS {
                break;
            }
            *to = *mappings.record(slot);
            if mappings.live(slot) != 0 {
                to.target |= LIVE;
            }
            slot += 1;
            count += 1;
        }
        Ok(count)
    }

    /// Save a mapping; its slot.
    pub fn save<C: CoreApi>(&mut self, core: &C, mapping: &Mapping) -> Result<u32, Status> {
        let mappings = self.open(core)?;
        let mut m = *mapping;
        let limits = TrackLimits::of(core.device_id()).ok_or(E_RANGE)?;
        let track = u32::from(m.track);
        // by number, before any call into the firmware: a track the device does not let be written
        let known = track < limits.sound_tracks || limits.fx_track == Some(track);
        // the other numbers in one test: a channel is 4 bits, a CC number and a knob value are 7
        if !known || (m.channel & 0xf0) | ((m.cc | m.from | m.to) & 0x80) != 0 {
            return Err(E_RANGE);
        }
        // the code of the knob if it is there now, to see that a mapping of it can act
        let code = match m.target {
            STOCK => {
                let row = self.host.stock_row(core, u32::from(m.code));
                let row = row
                    .filter(|&row| stock_knob::is_knob(row))
                    .ok_or(E_UNMAPPABLE)?;
                m.param = TargetId::new(stock_knob::check(row), 0);
                i32::from(m.code)
            }
            MODULE => {
                m.code = 0;
                core.parameter_code(m.param, track)
            }
            _ => return Err(E_CONTRACT),
        };
        if code >= 0 {
            if code as u32 > MAX_CODE {
                return Err(E_UNMAPPABLE);
            }
            if !self
                .host
                .object_of(code as u32, track)?
                .1
                .admits(limits, track)
            {
                return Err(E_RANGE);
            }
        } else if code != E_NOT_FOUND {
            // a module knob that is not there is saved: its module may be away, or the track has another machine
            return Err(code);
        }
        // SAFETY: the UI task, after `load`
        let slot = unsafe { mappings.save(core, &m) }?;
        self.changed();
        Ok(slot as u32)
    }

    /// Delete the mapping in `slot`; an empty slot stays as it is.
    pub fn delete<C: CoreApi>(&mut self, core: &C, slot: u32) -> Result<(), Status> {
        let mappings = self.open(core)?;
        if slot as usize >= SLOTS {
            return Err(E_RANGE);
        }
        // SAFETY: the UI task, after `load`
        unsafe { mappings.delete(core, slot as usize) }?;
        self.changed();
        Ok(())
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.stale.set(true);
    }

    /// A number that changes when the list can be different.
    pub fn revision(&self) -> u32 {
        self.revision
    }
}
