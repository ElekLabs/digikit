//! The knob behind a press of data knob N, from the page that is open (finding 250), as a mapping without a control.
use super::{Host, Midi};
use crate::mappings::{Mapping, CC, MODULE, STOCK};
use crate::stock_call::Set;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_sdk::proto::E_STATE;
use dkrt_sdk::{E_NOT_FOUND, E_RANGE, E_UNMAPPABLE};

impl<H: Host> Midi<H> {
    /// `E_STATE`: no parameter page is open. `E_RANGE`: the track may not be set. `E_NOT_FOUND`: no parameter on this knob. `E_UNMAPPABLE`: it cannot be mapped.
    pub(crate) fn knob<C: CoreApi>(
        &self,
        core: &C,
        limits: &TrackLimits,
        knob: u32,
    ) -> Result<Mapping, Status> {
        let page = self.host.open_page(core).ok_or(E_STATE)?;
        let track = self.host.page_track(page);
        // by the number, before any further call into the firmware for this track
        if !limits.writable(track) {
            return Err(E_RANGE);
        }
        let code = self.host.page_code(page, knob);
        if code == 0 {
            return Err(E_NOT_FOUND);
        }
        // the pages of the FX track's values give the selected track: the set of the code says which track it is
        let track = match self.host.parameter_set(code, track)?.1 {
            Set::Fx => limits.fx_track.ok_or(E_UNMAPPABLE)?,
            Set::Sound => track,
        };
        let mut m = Mapping {
            source: CC << 4,
            target: STOCK << 5 | track as u8,
            to: 127,
            code: code as u16,
            ..Mapping::NONE
        };
        if self.host.stock_row(core, code).is_none() {
            m.target = MODULE << 5 | track as u8;
            m.param = self.module_knob(core, code, track).ok_or(E_UNMAPPABLE)?;
        }
        self.bind(core, &mut m, limits)?;
        Ok(m)
    }

    /// The module parameter that has `code` on `track`.
    fn module_knob<C: CoreApi>(&self, core: &C, code: u32, track: u32) -> Option<TargetId> {
        let mut id = TargetId::new(0, 0);
        while self.host.next_parameter(&mut id) {
            if core.parameter_code(id, track) == code as i32 {
                return Some(id);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
