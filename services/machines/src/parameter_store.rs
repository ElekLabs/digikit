//! [`ParameterStore`] of the machines: a knob of a module's machine, in the parameter rows the service leases (docs/design/parameter-access.md). A row is its number in the
//! parameter table; the code the firmware knows it by is the table's first code plus that.
use crate::machines::Machines;
use crate::registry::{MAX_MACH, MAX_PARAM};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{unit_kind, DeclaredParameter};
use dkrt_abi::parameter::{ParameterInfo, Row, RowCode, Track, SCOPE_TRACK};
use dkrt_abi::provider::{ParameterStore, Status};
use dkrt_sdk::{limits, E_NOT_FOUND};
use dkrt_svc_rows::knob_rows::{Knob, KnobRows};

/// A module's rows are its machines' parameters, machine by machine in table order (`declared/lower`), and take free rows in that order: the knob of a row is the one as far
/// into the module's parameters as the row is into the module's rows.
impl<C: CoreApi> KnobRows<C> for Machines {
    const ROWS: u32 = MAX_PARAM as u32;

    fn knob(&self, core: &C, row: u32) -> Option<Knob> {
        let owners = self.reg().params.consumers::<_, MAX_PARAM>(core);
        let owner = *owners.get(row as usize)?;
        (owner != 0).then(|| Knob {
            owner,
            unit_kind: unit_kind::MACHINE,
            first_unit: 0,
            units: limits::MACHINE_ROWS as u32,
            nth: owners[..row as usize]
                .iter()
                .filter(|&&o| o == owner)
                .count() as u32,
        })
    }
}

impl<C: CoreApi> ParameterStore<C> for Machines {
    fn find(&self, core: &C, id: TargetId) -> Option<Row> {
        self.row_of(core, id)
    }

    fn id_at(&self, core: &C, index: u32) -> Option<TargetId> {
        self.nth_id(core, index)
    }

    fn info(&self, core: &C, row: Row) -> ParameterInfo {
        let (min, max) = self.declared_range(row.0 as usize).unwrap_or((0, 0));
        let mut entry = DeclaredParameter::EMPTY;
        let def = self
            .declared(core, row.0, &mut entry)
            .map_or(0, |_| entry.def.max(min).min(max));
        self.knob_info(core, row.0, SCOPE_TRACK, [min, max, def])
    }

    /// The parameter is there only on a track that has its machine: the firmware's setter would otherwise write the word another machine keeps in that place.
    fn row_code(&self, core: &C, row: Row, track: Track) -> Result<RowCode, Status> {
        let mut entry = DeclaredParameter::EMPTY;
        let knob = self.declared(core, row.0, &mut entry).ok_or(E_NOT_FOUND)?;
        let types = &self.reg().types;
        let ty = core.track_type(track.0);
        let at = (ty as u32).wrapping_sub(types.first()) as usize;
        if at >= MAX_MACH
            || types.consumer(core, ty as u32) != knob.owner
            || u32::from(self.machine_unit(at)) != entry.unit
        {
            return Err(E_NOT_FOUND);
        }
        Ok(RowCode(self.reg().params.first() + row.0))
    }
}
