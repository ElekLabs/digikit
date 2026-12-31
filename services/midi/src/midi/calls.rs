//! The calls that change the mappings (`dk_midi_add`, `_change`, `_delete`, `<dk/platform/midi.h>`), and the check that every call of a module starts with.
use super::list::Row;
use super::{Host, Midi};
use crate::mappings::Mapping;
use crate::stock_call::limits;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_RANGE;

/// The check of the UI task: the core's lists refuse every other one.
pub fn on_ui_task<C: CoreApi>(core: &C) -> Result<(), Status> {
    core.actions(0, &mut []).map(|_| ())
}

impl<H: Host> Midi<H> {
    /// What every call checks first: the UI task, mappings loaded and ours, and a device with known tracks.
    pub(crate) fn open<C: CoreApi>(&mut self, core: &C) -> Result<&'static TrackLimits, Status> {
        on_ui_task(core)?;
        self.load(core)?;
        limits(core.device_id()).ok_or(E_RANGE)
    }

    /// Add a mapping; its slot, or the slot of the one with its source, track and knob ([`Mappings::add`](crate::mappings::Mappings::add)).
    pub fn add<C: CoreApi>(&mut self, core: &C, mapping: &Mapping) -> Result<u32, Status> {
        let (limits, mappings) = (self.open(core)?, self.host.mappings());
        let mut m = *mapping;
        self.bind(core, &mut m, limits)?;
        // SAFETY: the UI task, after `load`
        let slot = unsafe { mappings.add(core, &m, limits) }?;
        self.changed();
        Ok(slot as u32)
    }

    /// Put `mapping` in the place of the row `seen`; only its `slot` and `mapping` count ([`Mappings::change`](crate::mappings::Mappings::change)).
    pub fn change<C: CoreApi>(
        &mut self,
        core: &C,
        seen: &Row,
        mapping: &Mapping,
    ) -> Result<u32, Status> {
        let (limits, mappings) = (self.open(core)?, self.host.mappings());
        let mut m = *mapping;
        self.bind(core, &mut m, limits)?;
        let slot = usize::from(seen.slot);
        // SAFETY: the UI task, after `load`
        let slot = unsafe { mappings.change(core, slot, &seen.mapping, &m, limits) }?;
        self.changed();
        Ok(slot as u32)
    }

    /// Delete the mapping of the row `seen`; an empty slot stays as it is. Only `slot` and `mapping` of the row count.
    pub fn delete<C: CoreApi>(&mut self, core: &C, seen: &Row) -> Result<(), Status> {
        self.open(core)?;
        let mappings = self.host.mappings();
        // SAFETY: the UI task, after `load`
        unsafe { mappings.delete(core, usize::from(seen.slot), &seen.mapping) }?;
        self.changed();
        Ok(())
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.stale = true;
    }

    /// A number that changes when a row of the list, or the list of actions, can be different.
    pub fn revision(&self) -> u32 {
        self.revision
    }
}
