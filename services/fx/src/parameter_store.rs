//! [`ParameterStore`] of the effects: a knob of a module's effect, in the parameter rows the service leases (docs/design/parameter-access.md). A row is effect row times
//! `WORDS` plus the knob's place; the code the firmware knows it by is the block's first code plus that. The value is the kit's, on the FX track.
use crate::fx::Fx;
use crate::image::{info, w, RAW_MAX, WORDS};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::unit_kind;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;
use dkrt_abi::parameter::{ParameterInfo, Row, RowCode, Track, SCOPE_KIT};
use dkrt_abi::provider::{ParameterStore, Status};
use dkrt_sdk::E_NOT_FOUND;
use dkrt_svc_rows::knob_rows::{Knob, KnobRows};

/// The knobs of an effect row are its effect's parameters in table order; the effect's place in its module's table is the row's among the module's rows.
impl<C: CoreApi> KnobRows<C> for Fx {
    const ROWS: u32 = (MAX_FX * WORDS) as u32;

    fn knob(&self, _: &C, row: u32) -> Option<Knob> {
        let (k, j) = (row as usize / WORDS, row as usize % WORDS);
        let owner = self.effects().effect(k)?.module();
        if !self.knobs().is_knob(k, j) {
            return None;
        }
        let unit = self
            .effects()
            .of_module(owner)
            .iter()
            .position(|r| r == k)?;
        Some(Knob {
            owner: owner.byte(),
            unit_kind: unit_kind::EFFECT,
            first_unit: unit as u32,
            units: 1,
            nth: j as u32,
        })
    }
}

impl<C: CoreApi> ParameterStore<C> for Fx {
    fn find(&self, core: &C, id: TargetId) -> Option<Row> {
        self.row_of(core, id)
    }

    fn id_at(&self, core: &C, index: u32) -> Option<TargetId> {
        self.nth_id(core, index)
    }

    fn info(&self, core: &C, row: Row) -> ParameterInfo {
        let def = self
            .knobs()
            .default_raw(row.0 as usize / WORDS, row.0 as usize % WORDS);
        self.knob_info(core, row.0, SCOPE_KIT, (0, RAW_MAX), Some(def))
    }

    fn row_code(&self, core: &C, row: Row, _: Track) -> Result<RowCode, Status> {
        self.knob(core, row.0).ok_or(E_NOT_FOUND)?;
        // SAFETY: the table is bound while the service runs, and a knob is there only then
        let first = unsafe { iw(info(core), w::P_FIRST) };
        Ok(RowCode(first + row.0))
    }
}
