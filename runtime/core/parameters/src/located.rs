//! [`Located`]: who answers for a parameter id. An id of the device's knobs belongs to the store of those knobs; every other id to a module's declaration and the
//! store that holds its row.
use crate::declarations::{locate, Declarations, Found};
use crate::stores::Stores;
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::{
    device_scope, ParameterInfo, ParameterPlace, RowCode, Track, DEVICE_KNOBS,
};
use dkrt_abi::provider::Status;
use dkrt_sdk::E_NOT_FOUND;

#[derive(Clone, Copy, Debug)]
pub enum Located {
    Declared(ParameterPlace),
    Knob(u32),
    /// A setting in a word of its module, at this address.
    Word(u32),
}

impl Located {
    /// Find `id`, and write to `info` what a gate needs of it. `row` completes it: a declared parameter's range, and all the facts of a knob, whose scope its item
    /// number says (an unknown knob is refused there).
    #[inline(never)]
    pub fn find(
        declarations: &impl Declarations,
        id: TargetId,
        info: &mut ParameterInfo,
    ) -> Result<Located, Status> {
        if id.module.0 == DEVICE_KNOBS {
            info.scope = device_scope(id.item.0).ok_or(E_NOT_FOUND)?;
            return Ok(Located::Knob(id.item.0));
        }
        Ok(match locate(declarations, id, info)? {
            Found::Place(at) => Located::Declared(at),
            Found::Word(address) => Located::Word(address),
        })
    }

    /// The number of the row that a value is read from or written to on `track`: `row` without the facts of a knob of the device.
    pub fn value_row(
        &self,
        stores: &Stores,
        track: Track,
        info: &mut ParameterInfo,
    ) -> Result<RowCode, Status> {
        if let Located::Knob(item) = self {
            if let Some(found) = stores.device_knob_code(*item, track) {
                return found;
            }
        }
        self.row(stores, Some(track), info)
    }

    /// The firmware's number of the row on `track` (`None`: of any track).
    #[inline(never)]
    pub fn row(
        &self,
        stores: &Stores,
        track: Option<Track>,
        info: &mut ParameterInfo,
    ) -> Result<RowCode, Status> {
        match self {
            Located::Declared(at) => stores.row_code(at, track, &mut info.range),
            Located::Knob(item) => stores.device_knob(*item, track, info),
            // no firmware row: no knob of a page, and no CC code
            Located::Word(_) => Err(E_NOT_FOUND),
        }
    }
}
