//! [`ParameterStore`] of the effects: the parameter row that holds a knob of a module's effect (docs/design/parameter-access.md). The knobs of an effect row are its
//! effect's parameters in table order, and the effect's place in its module's table is the row's among the module's rows. A row is effect row times `WORDS` plus the knob's
//! place; the code the firmware knows it by is the block's first code plus that. The value is the kit's, on the FX track.
use crate::effects::ModuleOwner;
use crate::fx::Fx;
use crate::image::{info, w, RAW_MAX, WORDS};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::unit_kind;
use dkrt_abi::mem::iw;
use dkrt_abi::parameter::{ParameterPlace, ParameterRange, RowCode, Track};
use dkrt_abi::provider::{ParameterStore, Status};
use dkrt_sdk::E_NOT_FOUND;

impl<C: CoreApi> ParameterStore<C> for Fx {
    fn row_code(
        &self,
        core: &C,
        at: &ParameterPlace,
        _: Option<Track>,
        range: &mut ParameterRange,
    ) -> Result<RowCode, Status> {
        if u32::from(at.unit_kind) != unit_kind::EFFECT {
            return Err(E_NOT_FOUND);
        }
        let j = usize::from(at.in_unit);
        let k = ModuleOwner::of_record(usize::from(at.owner).wrapping_sub(1))
            .and_then(|owner| self.effects().of_module(owner).nth(usize::from(at.unit)))
            .filter(|&k| self.knobs().is_knob(k, j))
            .ok_or(E_NOT_FOUND)?;
        // a knob's row is raw 0 .. 0x7f00; its default is the declared float as the service placed it
        (range.min, range.max, range.def) = (0, RAW_MAX, self.knobs().default_raw(k, j));
        // SAFETY: the table is bound while the service runs, and a knob is there only then
        let first = unsafe { iw(info(core), w::P_FIRST) };
        Ok(RowCode(first + (k * WORDS + j) as u32))
    }
}
