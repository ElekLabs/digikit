//! [`ParameterStore`] of the machines: the parameter row that holds a knob of a module's machine (docs/design/parameter-access.md). A module's rows are its machines'
//! parameters, machine by machine in table order (`declared/lower`), and take free rows in that order; the code the firmware knows a row by is the table's first code plus
//! its number.
use crate::machines::Machines;
use crate::registry::{MAX_MACH, MAX_PARAM};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::unit_kind;
use dkrt_abi::parameter::{ParameterPlace, ParameterRange, RowCode, Track};
use dkrt_abi::provider::{ParameterStore, Status};
use dkrt_sdk::proto::E_SET_NO_PROJECT;
use dkrt_sdk::E_NOT_FOUND;

impl<C: CoreApi> ParameterStore<C> for Machines {
    /// The parameter is there only on a track that has its machine: the firmware's setter would otherwise write the word another machine keeps in that place. The row
    /// steps by its own range (a tune knob has the stock row's), and holds the default inside it.
    fn row_code(
        &self,
        core: &C,
        at: &ParameterPlace,
        track: Option<Track>,
        range: &mut ParameterRange,
    ) -> Result<RowCode, Status> {
        if u32::from(at.unit_kind) != unit_kind::MACHINE {
            return Err(E_NOT_FOUND);
        }
        let owners = self.reg().params.consumers::<_, MAX_PARAM>(core);
        let row = (0..MAX_PARAM)
            .filter(|&k| owners[k] == at.owner)
            .nth(usize::from(at.in_kind))
            .ok_or(E_NOT_FOUND)?;
        if let Some(track) = track {
            let types = &self.reg().types;
            let ty = core.track_type(track.0);
            // the gate admitted the track, so no type means no project yet, not a track without the parameter
            if ty < 0 {
                return Err(E_SET_NO_PROJECT);
            }
            let k = (ty as u32).wrapping_sub(types.first()) as usize;
            if k >= MAX_MACH
                || types.consumer(core, ty as u32) != at.owner
                || u16::from(self.machine_unit(k)) != at.unit
            {
                return Err(E_NOT_FOUND);
            }
        }
        if let Some((min, max)) = self.declared_range(row) {
            (range.min, range.max, range.def) = (min, max, range.def.max(min).min(max));
        }
        Ok(RowCode(self.reg().params.first() + row as u32))
    }
}
