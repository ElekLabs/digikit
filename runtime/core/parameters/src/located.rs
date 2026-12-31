//! [`Located`]: who answers for a parameter id. An id of the device's knobs belongs to the store of those knobs; every other id to a module's declaration and the
//! store that holds its row.
use crate::declarations::{locate, Declarations};
use crate::stores::Stores;
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::{
    ParameterInfo, ParameterPlace, RowCode, Track, DEVICE_KNOBS, SCOPE_TRACK,
};
use dkrt_abi::provider::Status;

#[derive(Clone, Copy, Debug)]
pub enum Located {
    Declared(ParameterPlace),
    Knob(u32),
}

impl Located {
    /// Find `id`, and write to `info` what a gate needs of it. `row` completes it: a declared parameter's range, and all the facts of a knob, which is always a
    /// track's (an unknown knob is refused there).
    #[inline(never)]
    pub fn find(
        declarations: &impl Declarations,
        id: TargetId,
        info: &mut ParameterInfo,
    ) -> Result<Located, Status> {
        if id.module.0 == DEVICE_KNOBS {
            info.scope = SCOPE_TRACK;
            return Ok(Located::Knob(id.item.0));
        }
        locate(declarations, id, info).map(Located::Declared)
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
        }
    }
}
